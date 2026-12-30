"""Verify every case app's synthetic operation on the dedicated English AVD."""

import time, re, xml.etree.ElementTree as et
from apps.companion import device as d
from scripts.validate import read


def tap(lab, text):
    d.shell("uiautomator", "dump", "/data/local/tmp/droidlab.xml")
    xml = et.fromstring(d.shell("cat", "/data/local/tmp/droidlab.xml"))
    n = next(
        (
            x
            for x in xml.iter()
            if x.get("package") == d.package(lab) and x.get("text") == text
        ),
        None,
    )
    if n is None:
        raise ValueError((text, [x.get("text") for x in xml.iter() if x.get("text")]))
    x, y, r, b = map(int, re.findall(r"\d+", n.get("bounds")))
    d.shell("input", "tap", str((x + r) // 2), str((y + b) // 2))
    time.sleep(0.35)


for lab in read():
    if lab["id"] not in d.OUTPUTS:
        continue
    d.prepare(lab)
    time.sleep(1.5)
    assert d.evidence(lab) == [False, False]
    f = lab["fixture"]
    tap(lab, f["options"][f["target"]])
    assert d.evidence(lab) == [True, False], lab["id"]
    d.shell("input", "swipe", "540", "1900", "540", "700", "450")
    time.sleep(0.6)
    tap(lab, lab["choices"][lab["answer"]])
    assert d.evidence(lab) == [True, True], lab["id"]
    print(lab["id"], lab["app"], "0 → 60 → 100", flush=True)
