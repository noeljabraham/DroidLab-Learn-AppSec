"""Run explicitly on a disposable DroidLab AVD only."""

from apps.companion import device as d
import time, re

lab = dict(id="LAB-001", app="CalcPlus")
pkg = d.package(lab)
assert d.ready()
d.prepare(lab)
assert d.evidence(lab) == [False] * 5
print("initial 0")
for index, p in enumerate(d.PERMS):
    d.shell("pm", "revoke", pkg, "android.permission." + p)
    assert d.evidence(lab) == [True] * (index + 1) + [False] * (4 - index)
    print("partial", 20 * (index + 1))
d.launch(lab)
time.sleep(3)
d.shell("uiautomator", "dump", "/data/local/tmp/droidlab.xml")
xml = d.shell("cat", "/data/local/tmp/droidlab.xml")
for key in "2+3=":
    node = next(
        (
            s
            for s in xml.split("<node")
            if 'text="' + key + '"' in s and 'package="' + pkg + '"' in s
        ),
        None,
    )
    assert node, xml[:600]
    x, y, r, b = map(int, re.findall(r"\d+", node.split('bounds="')[1].split('"')[0]))
    d.shell("input", "tap", str((x + r) // 2), str((y + b) // 2))
assert all(d.evidence(lab))
print("calculation 100")
d.prepare(lab)
assert not any(d.evidence(lab))
print("reset 0")
