"""Run only on the disposable project AVD. Never use Gradle connected tests."""

from apps.companion import device as d
import sys

d.boot()
failed = []
for app in d.APPS:
    if len(sys.argv) > 1 and app not in sys.argv[1:]:
        continue
    print("Testing", app, flush=True)
    lab = dict(id="LAB-001" if app == "CalcPlus" else "LAB-000", app=app)
    apk = next(
        (d.ROOT / "android/build/outputs/apk/androidTest" / app.lower() / "debug").glob(
            "*.apk"
        )
    )
    assert "Success" in d.adb("install", "-r", str(d.apk(app)))
    assert "Success" in d.adb("install", "-r", str(apk))
    result = d.shell(
        "am",
        "instrument",
        "-w",
        d.package(lab) + ".test/androidx.test.runner.AndroidJUnitRunner",
    )
    print(result, flush=True)
    if "OK (2 tests)" not in result:
        failed.append(app)
assert not failed, failed
