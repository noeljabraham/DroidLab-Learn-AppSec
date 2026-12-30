import hashlib, json, os, platform, re, shutil, subprocess, time
from pathlib import Path
import psutil

ROOT = Path(__file__).resolve().parents[2]
SDK = Path(
    os.environ.get("ANDROID_HOME")
    or os.environ.get("ANDROID_SDK_ROOT")
    or Path.home()
    / (
        "Library/Android/sdk"
        if platform.system() == "Darwin"
        else "AppData/Local/Android/Sdk"
        if os.name == "nt"
        else "Android/Sdk"
    )
)
AVD = ROOT / ".avd"
NAME = "DroidLab_Studio"
SERIAL = "emulator-5680"
EXT = ".exe" if os.name == "nt" else ""
EMU = SDK / "emulator" / ("emulator" + EXT)
ADB = SDK / "platform-tools" / ("adb" + EXT)
MANAGER = SDK / "cmdline-tools/latest/bin" / ("avdmanager.bat" if EXT else "avdmanager")
PERMS = ["CAMERA", "RECORD_AUDIO", "READ_CONTACTS", "ACCESS_COARSE_LOCATION"]
ENV = dict(os.environ, ANDROID_HOME=str(SDK), ANDROID_AVD_HOME=str(AVD))
APPS = "CalcPlus VaultNotes PocketBank CampusConnect PhotoBox ChatSpace HealthRecord ShopEasy LocationMate SecureFiles DeviceCare Agent".split()
STATE = ROOT / ".state"
STATE.mkdir(mode=0o700, exist_ok=True)
ACTIVE = STATE / "active"


def run(*args, timeout=10, stdin=None):
    r = subprocess.run(args, input=stdin, capture_output=True, timeout=timeout, env=ENV)
    if r.returncode:
        raise RuntimeError(
            (r.stderr or r.stdout).decode(errors="replace")[-350:]
            or "SDK command failed"
        )
    return r.stdout.decode(errors="replace").strip()


def identity():
    return (
        run(ADB, "-s", SERIAL, "emu", "avd", "name", timeout=3).splitlines()[0] == NAME
        and (AVD / (NAME + ".ini")).is_file()
        and Path(
            run(ADB, "-s", SERIAL, "emu", "avd", "path", timeout=3).splitlines()[0]
        ).resolve()
        == (AVD / (NAME + ".avd")).resolve()
    )


def adb(*args):
    if not identity():
        raise RuntimeError("Training emulator identity mismatch")
    return run(ADB, "-s", SERIAL, *args, timeout=60)


def shell(*args):
    return adb("shell", *args)


def ready():
    if not (AVD / (NAME + ".ini")).is_file():
        return False
    try:
        return shell("getprop", "sys.boot_completed") == "1"
    except (OSError, RuntimeError, subprocess.TimeoutExpired, IndexError):
        return False


def images():
    abi = (
        "arm64-v8a" if platform.machine().lower() in ("arm64", "aarch64") else "x86_64"
    )
    return sorted(
        [
            ";".join(p.parent.relative_to(SDK).parts)
            for p in SDK.glob("system-images/android-*/*/" + abi + "/system.img")
            if re.fullmatch(r"android-(3[0-9]|4[0-9])[.\w-]*", p.parents[2].name)
            and re.fullmatch(r"[a-z0-9_]+", p.parents[1].name)
        ],
        reverse=True,
    )


def health():
    try:
        accel = run(EMU, "-accel-check").splitlines()[2]
    except Exception:
        accel = "Unavailable"
    return dict(
        sdk=all(p.is_file() for p in (ADB, EMU, MANAGER)),
        images=images(),
        acceleration=accel,
        ram=round(psutil.virtual_memory().total / 2**30),
        disk=shutil.disk_usage(ROOT).free // 2**30,
        os=platform.system(),
        ready=ready(),
        active=ACTIVE.read_text() if ACTIVE.exists() else "",
    )


def boot(enhanced=False):
    if ready():
        return
    AVD.mkdir(exist_ok=True)
    if not images():
        raise RuntimeError(
            "Install an API 30+ system image matching your CPU in SDK Manager."
        )
    if not (AVD / (NAME + ".ini")).exists():
        run(
            MANAGER,
            "create",
            "avd",
            "-n",
            NAME,
            "-k",
            images()[0],
            "-d",
            "pixel_6",
            stdin=b"no\n",
            timeout=90,
        )
    with (AVD / "log").open("ab") as log:
        p = subprocess.Popen(
            [
                EMU,
                "-avd",
                NAME,
                "-port",
                "5680",
                "-memory",
                "4096" if enhanced else "3072",
                "-no-snapshot",
                "-no-audio",
                *(["-no-window"] if os.getenv("DROIDLAB_HEADLESS") else []),
            ],
            env=ENV,
            stdout=log,
            stderr=log,
        )
    for _ in range(120):
        if ready():
            return
        if p.poll() is not None:
            break
        time.sleep(2)
    raise RuntimeError("Boot failed. Check port 5680 and .avd/log, then retry.")


def apk(app):
    if app not in APPS:
        raise ValueError("Unapproved package")
    return next(
        (ROOT / "android/build/outputs/apk" / app.lower() / "debug").glob("*.apk"), None
    )


def checksum(path):
    with path.open("rb") as bundle:
        return hashlib.file_digest(bundle, "sha256").hexdigest()


def seal():
    (STATE / "apk.json").write_text(
        json.dumps({a: checksum(apk(a)) for a in APPS if apk(a)})
    )


def package(lab):
    if lab["app"] not in APPS:
        raise ValueError()
    return "academy.droidlab." + lab["app"].lower()


def denied(pkg):
    info = shell("dumpsys", "package", pkg)
    result = []
    for perm in PERMS:
        match = re.search(
            r"android\.permission\." + perm + r": granted=(true|false)", info
        )
        if not match:
            raise RuntimeError(
                "Permission evidence unavailable. Prepare the lab again."
            )
        result.append(match[1] == "false")
    return result


def launch(lab):
    shell(
        "am",
        "start",
        "-n",
        package(lab) + "/academy.droidlab.MainActivity",
        "--es",
        "lab",
        lab["id"],
    )


def prepare(lab):
    app = lab["app"]
    path = apk(app)
    if (
        not path
        or not (STATE / "apk.json").exists()
        or checksum(path) != json.loads((STATE / "apk.json").read_text()).get(app)
    ):
        raise RuntimeError("Build and seal the training APK first. See README.")
    boot()
    ACTIVE.write_text("")
    pkg = package(lab)
    if "Success" not in adb("install", "-r", str(path)) or "Success" not in shell(
        "pm", "clear", pkg
    ):
        raise RuntimeError("Install or reset failed")
    if lab["id"] == "LAB-001":
        for perm in PERMS:
            shell("pm", "grant", pkg, "android.permission." + perm)
        if any(denied(pkg)):
            raise RuntimeError("Initial grants incomplete")
    launch(lab)
    ACTIVE.write_text(lab["id"])


OUTPUTS = {
    "LAB-007": "Private draft • Draft 07",
    "LAB-015": "Region 7",
    "LAB-021": "Support export • Theme, Screen density",
    "LAB-022": "Stored keys • theme",
    "LAB-024": "A7 • CS7",
    "LAB-054": "Accepted quantities • 1, 2, 3, 4, 5",
    "LAB-057": "Public preview • New message",
    "LAB-058": "Diagnostic • 408",
    "LAB-066": "Matched calls • C8",
    "LAB-085": "Managed policy preview • 300 seconds",
    "LAB-112": "Private caption • Lake at dusk",
}


def evidence(lab):
    if not ACTIVE.exists() or ACTIVE.read_text() != lab["id"]:
        raise RuntimeError("Prepare this lab first.")
    pkg = package(lab)
    calc = lab["id"] == "LAB-001"
    try:
        marker = shell(
            "run-as", pkg, "cat", "files/" + ("solved" if calc else "decision")
        )
    except RuntimeError:
        marker = ""
    if calc:
        return denied(pkg) + [marker == "ok"]
    parts = marker.split(":")
    if len(parts) != 3 or parts[0] != lab["id"]:
        return [False, False]
    fixture = parts[1] == str(lab["fixture"]["target"])
    if fixture and lab["id"] in OUTPUTS:
        fixture = shell("run-as", pkg, "cat", "files/result") == OUTPUTS[lab["id"]]
    return [fixture, parts[2] == str(lab["answer"])]


if __name__ == "__main__":
    seal()
