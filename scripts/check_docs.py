import re
from pathlib import Path

for name in "README ARCHITECTURE IMPLEMENTATION_PLAN PROGRESS CURRICULUM SECURITY TESTING DEVELOPMENT_HANDOFF CONTENT-LICENSE THIRD_PARTY_NOTICES CONTRIBUTING CODE_OF_CONDUCT GOVERNANCE CHANGELOG CONTRIBUTORS".split():
    assert Path(name + ".md").read_text().strip(), name
for p in [*Path(".").glob("*.md"), *Path("docs").glob("*.md")]:
    for url in re.findall(r"\]\(([^)]+)\)", p.read_text()):
        if not url.startswith(("https://", "http://", "#")):
            assert (p.parent / url.split("#")[0]).exists(), (p, url)
print("Documentation files and local links present")
