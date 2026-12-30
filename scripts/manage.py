"""Cross-platform developer launcher. Run from the project root."""

import os, sys, platform, subprocess, shutil, venv, json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
os.environ["NEXT_TELEMETRY_DISABLED"] = "1"
os.environ["DO_NOT_TRACK"] = "1"
win = os.name == "nt"
python = ROOT / ".venv" / ("Scripts/python.exe" if win else "bin/python")
npm = "npm.cmd" if win else "npm"


def run(*args, cwd=ROOT):
    subprocess.run(args, check=True, cwd=cwd)


def setup():
    print(
        platform.system(),
        platform.machine(),
        shutil.disk_usage(ROOT).free // 2**30,
        "GiB free",
    )
    if sys.version_info < (3, 11):
        sys.exit("Use Python 3.12 with venv.")
    if not shutil.which(npm):
        sys.exit("Install Node 22+ from nodejs.org, then retry.")
    if not python.exists():
        venv.create(".venv", with_pip=True)
    if subprocess.call([python, "-c", "import pip"], stderr=subprocess.DEVNULL):
        run(python, "-m", "ensurepip")
    run(python, "-m", "pip", "install", "-r", "requirements.txt")
    run(python, "scripts/validate.py")
    run(npm, "ci", cwd="apps/web")
    run(python, "scripts/notices.py")
    run(npm, "run", "build", cwd="apps/web")
    run(python, "scripts/manage.py", "android", *sys.argv[2:])
    run(python, "-m", "pytest", "-q", "tests")
    print("Setup complete. Run ./start.sh or .\\start.ps1")


def android():
    from apps.companion import device as d

    print(json.dumps(d.health(), indent=2))
    if not d.images():
        print(
            "Install an API 30+ image for your CPU via Android Studio SDK Manager. No image downloaded."
        )
    if (
        not shutil.which("java")
        or not (d.SDK / "platforms/android-36").exists()
        or not d.EMU.exists()
    ):
        print(
            "Browser and SQLite ready. For Android install JDK 17+, SDK platform 36, platform-tools, command-line tools and Emulator. Set ANDROID_HOME and repeat setup."
        )
        return
    variant = sys.argv[2] if len(sys.argv) > 2 else "CalcPlus"
    if variant not in d.APPS + ["all"]:
        sys.exit("Choose one training app or all.")
    os.environ["ANDROID_HOME"] = str(d.SDK)
    d.AVD.mkdir(exist_ok=True)
    run(
        str(ROOT / "android" / ("gradlew.bat" if win else "gradlew")),
        "assemble"
        + ("" if variant == "all" else variant.lower().capitalize())
        + "Debug",
        cwd="android",
    )
    d.seal()


def main():
    action = sys.argv[1]
    if action == "setup":
        return setup()
    if action == "update":
        run("git", "pull", "--ff-only")
        return setup()
    if not python.exists():
        sys.exit("Run setup first.")
    if Path(sys.prefix).resolve() != (ROOT / ".venv").resolve():
        sys.exit(subprocess.call([python, *sys.argv]))
    sys.path.insert(0, str(ROOT))
    if action == "android":
        return android()
    import psutil
    from apps.companion import device as d

    pid = d.STATE / "launcher.json"
    if action == "stop":
        if pid.exists():
            n, created = json.loads(pid.read_text())
            try:
                p = psutil.Process(n)
                if (
                    p.create_time() == created
                    and p.cmdline()[-2:] == ["-m", "apps.companion.main"]
                    and Path(p.cwd()).resolve() == ROOT
                ):
                    p.terminate()
            except psutil.NoSuchProcess:
                pass
        if d.ready():
            d.adb("emu", "kill")
    elif action == "start":
        if not (ROOT / "apps/web/out/index.html").exists():
            sys.exit("Run setup to export the web interface.")
        p = subprocess.Popen([python, "-m", "apps.companion.main"])
        pid.write_text(json.dumps([p.pid, psutil.Process(p.pid).create_time()]))
        try:
            sys.exit(p.wait())
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
