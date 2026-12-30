import json, re, sys, hashlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from apps.companion.device import APPS, OUTPUTS


def validate(records):
    try:
        return check(records)
    except (TypeError, KeyError) as e:
        raise ValueError("Missing or malformed lab field " + str(e)) from e


def check(records):
    ids = set()
    for l in records:
        key = l["id"]
        if not re.fullmatch("LAB-[0-9]{3,5}", key) or key in ids:
            raise ValueError(key)
        ids.add(key)
        for field in "title module level scene theory app initial reset standard version objective question evidence configuration".split():
            if not isinstance(l[field], str) or not l[field].strip():
                raise ValueError(key + " " + field)
        for field in "choices hints tasks refs rubric".split():
            if (
                not isinstance(l[field], list)
                or len(l[field]) < 2
                or not all(isinstance(x, str) and x.strip() for x in l[field])
            ):
                raise ValueError(key + " " + field)
        if key != "LAB-001":
            f = l["fixture"]
            if (
                set(f) != {"prompt", "target", "options"}
                or not isinstance(f["options"], list)
                or not isinstance(f["prompt"], str)
                or not f["prompt"].strip()
                or len(f["options"]) != 3
                or len(set(f["options"])) != 3
                or not all(isinstance(v, str) and v.strip() for v in f["options"])
                or type(f["target"]) != int
                or f["target"] not in range(3)
            ):
                raise ValueError("Invalid fixture " + key)
        if (
            set(l)
            - set(
                "id module title level minutes requires app scene theory objective question choices answer version configuration initial reset tasks hints evidence check weights standard refs rubric pass fixture".split()
            )
            or l["app"] not in APPS
            or (key == "LAB-001" and l["app"] != "CalcPlus")
            or type(l["answer"]) != int
            or l["check"] != ("permissions" if key == "LAB-001" else "decision")
            or len(set(l["choices"])) != 2
            or len(l["choices"]) != 2
            or l["answer"] not in (0, 1)
            or not all(
                re.fullmatch(
                    r"https://(developer.android.com|mas.owasp.org)/[\w/.-]+", r
                )
                for r in l["refs"]
            )
            or not 0 < l["pass"] <= 100
            or not 0 < l["minutes"] <= 240
            or not isinstance(l["requires"], list)
            or not set(l["requires"]) <= ids - {key}
            or sum(l["weights"]) != 100
            or l["weights"] != ([20] * 5 if key == "LAB-001" else [60, 40])
        ):
            raise ValueError("Invalid rule or fixture " + key)
    return records


def read():
    return validate(
        sorted(
            [json.loads(p.read_text()) for p in (ROOT / "labs").glob("*/*/lab.json")],
            key=lambda x: x["id"],
        )
    )


if __name__ == "__main__":
    labs = read()
    if (
        not {f"LAB-{n:03}" for n in range(1, 121)} <= {l["id"] for l in labs}
        or len({l["module"] for l in labs}) < 12
    ):
        raise ValueError("Incomplete syllabus")
    (ROOT / "apps/web/public/labs.json").write_text(json.dumps(labs))
    (ROOT / "android/src/main/assets/cases.json").write_text(
        json.dumps(
            {
                l["id"]: {
                    k: l[k] for k in ["app", "scene", "choices", "fixture"] if k in l
                }
                for l in labs
            }
        )
    )
    (ROOT / "android/src/androidTest/assets/expected.json").write_text(
        json.dumps({l["id"]: l["answer"] for l in labs})
    )
    lines = [
        "# Laboratory coverage",
        "",
        "All entries have validated declarative fixtures. Decision cases are introductory simulations. A passing case does not verify implementation of the named coding task or project.",
        "",
        "ID | Module | Title | App | Prerequisites | Assessment and verification",
        "---|---|---|---|---|---",
    ]
    verified = json.loads((ROOT / "curriculum/verified.json").read_text())
    for l in labs:
        status = "Definition validated, interaction unverified"
        if (
            verified.get(l["id"])
            == hashlib.sha256(json.dumps(l, sort_keys=True).encode()).hexdigest()
        ):
            status = "Browser rule and Android case UI tested (simulation)"
            if l["id"] == "LAB-001":
                status = "Live Android Settings, arithmetic, reset, browser simulation and XP tested"
            elif l["id"] in OUTPUTS:
                status += " + native synthetic output verified"
            if l["id"] in [
                "LAB-035",
                "LAB-054",
                "LAB-057",
                "LAB-058",
                "LAB-060",
                "LAB-097",
            ]:
                status += " + separate Kotlin workbook"
            if l["module"] == "Capstone projects":
                status += " + written rubric, project review pending"
        lines.append(
            " | ".join(
                [
                    l["id"],
                    l["module"],
                    l["title"],
                    l["app"],
                    ", ".join(l["requires"]) or "None",
                    status,
                ]
            )
        )
    (ROOT / "docs/COVERAGE.md").write_text("\n".join(lines) + "\n")
    print(len(labs), "validated")
