"""English dedicated AVD only. Revoke the training grants via Android Settings."""

import re, time, xml.etree.ElementTree as et
from apps.companion import device as d

lab = {"id": "LAB-001", "app": "CalcPlus"}
d.prepare(lab)
d.shell(
    "am",
    "start",
    "-a",
    "android.settings.APPLICATION_DETAILS_SETTINGS",
    "-d",
    "package:" + d.package(lab),
)


def screen():
    time.sleep(0.6)
    d.shell("uiautomator", "dump", "/data/local/tmp/droidlab.xml")
    xml = et.fromstring(d.shell("cat", "/data/local/tmp/droidlab.xml"))
    return {
        n.get("text").replace("’", "'"): n.get("bounds")
        for n in xml.iter()
        if n.get("text")
        and n.get("package")
        in (
            "com.android.settings",
            "com.google.android.permissioncontroller",
            "com.android.permissioncontroller",
        )
    }


def tap(items, *labels):
    label = next((l for l in labels if l in items), None)
    assert label, list(items)
    x, y, r, b = map(int, re.findall(r"\d+", items[label]))
    d.shell("input", "tap", str((x + r) // 2), str((y + b) // 2))


info = screen()
assert "CalcPlus" in info
tap(info, "Permissions")
for i, labels in enumerate(
    [["Camera"], ["Microphone"], ["Contacts and accounts", "Contacts"], ["Location"]]
):
    current = screen()
    assert "CalcPlus" in current
    tap(current, *labels)
    tap(screen(), "Don't allow", "Deny")
    prompt = screen()
    if "Don't allow anyway" in prompt:
        tap(prompt, "Don't allow anyway")
    if "App permissions" not in prompt:
        d.shell("input", "keyevent", "KEYCODE_BACK")
    print(labels[0], d.evidence(lab), flush=True)
    assert d.evidence(lab) == [True] * (i + 1) + [False] * (4 - i)
d.prepare(lab)
assert not any(d.evidence(lab))
