"""Declarative CTF challenge loader, validator, and public/private splitter."""

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CHALLENGES_DIR = ROOT / "challenges"

VALID_DIFFICULTIES = {"Beginner", "Easy", "Medium", "Hard", "Expert"}
VALID_ASSESSMENT_TYPES = {
    "genuine_android_practical",
    "android_hosted_simulation",
    "browser_simulation",
    "prepared_evidence",
    "secure_coding",
    "instructor_reviewed",
}
VALID_FLAG_MECHANISMS = {
    "static_practice",
    "per_participant",
    "per_team",
    "completion_token",
    "multi_stage",
    "instructor_approved",
    "auto_validated",
}


def validate_challenge_pack(pack_dir: Path) -> dict:
    """Validate a declarative challenge directory and return its merged definition."""
    meta_path = pack_dir / "challenge.json"
    desc_path = pack_dir / "description.md"
    hints_path = pack_dir / "hints.json"
    assess_path = pack_dir / "assessment.json"

    for p in (meta_path, desc_path, hints_path, assess_path):
        if not p.is_file():
            raise ValueError(f"Missing {p.name} in {pack_dir}")

    meta = json.loads(meta_path.read_text(encoding="utf-8"))
    hints = json.loads(hints_path.read_text(encoding="utf-8"))
    assessment = json.loads(assess_path.read_text(encoding="utf-8"))
    description = desc_path.read_text(encoding="utf-8").strip()

    cid = meta.get("id", "")
    if not re.fullmatch(r"CTF-[0-9]{3,5}", cid):
        raise ValueError(f"Invalid challenge ID: {cid}")
    if meta.get("difficulty") not in VALID_DIFFICULTIES:
        raise ValueError(f"Invalid difficulty for {cid}")
    if meta.get("assessment_type") not in VALID_ASSESSMENT_TYPES:
        raise ValueError(f"Invalid assessment_type for {cid}")
    if meta.get("flag_mechanism") not in VALID_FLAG_MECHANISMS:
        raise ValueError(f"Invalid flag_mechanism for {cid}")
    if not isinstance(meta.get("points"), int) or meta["points"] <= 0:
        raise ValueError(f"Invalid points for {cid}")
    if not isinstance(hints, list) or len(hints) < 1:
        raise ValueError(f"Hints must be a non-empty list for {cid}")
    for h in hints:
        if not isinstance(h.get("text"), str) or not h["text"].strip():
            raise ValueError(f"Invalid hint text for {cid}")
        if not isinstance(h.get("cost"), int) or h["cost"] < 0:
            raise ValueError(f"Invalid hint cost for {cid}")

    # Load optional fixtures
    fixtures = {}
    fix_dir = pack_dir / "fixtures"
    if fix_dir.is_dir():
        for fp in sorted(fix_dir.iterdir()):
            if fp.is_file():
                fixtures[fp.name] = fp.read_text(encoding="utf-8")

    return {
        **meta,
        "description": description,
        "hints": hints,
        "assessment": assessment,
        "fixtures": fixtures,
        "path": str(pack_dir.relative_to(ROOT)),
    }


def load_all_challenges() -> dict[str, dict]:
    """Load all validated challenges from challenges/ and curriculum/ctf_catalog.json."""
    result: dict[str, dict] = {}
    if CHALLENGES_DIR.is_dir():
        for meta_path in sorted(CHALLENGES_DIR.glob("*/*/challenge.json")):
            pack = validate_challenge_pack(meta_path.parent)
            cid = pack["id"]
            if cid in result:
                raise ValueError(f"Duplicate challenge ID: {cid}")
            result[cid] = pack
    catalog_path = ROOT / "curriculum" / "ctf_catalog.json"
    if catalog_path.is_file():
        for item in json.loads(catalog_path.read_text(encoding="utf-8")):
            cid = item.get("id", "")
            if cid and cid not in result:
                result[cid] = item
    return result


def sanitize_for_public(challenge: dict, include_solution: bool = False) -> dict:
    """
    Strip server-only competitive answer keys and reference solutions
    before returning challenge data to unauthenticated/student clients.
    """
    assessment = challenge.get("assessment", {})
    public_assessment = {
        "validation_type": assessment.get("validation_type", ""),
        "objectives": assessment.get("objectives", []),
        "evidence_fields": assessment.get("evidence_fields", []),
        "simulator": assessment.get("simulator", ""),
    }
    if include_solution:
        public_assessment["explanation"] = assessment.get("explanation", "")
        public_assessment["reference_solution"] = assessment.get("reference_solution", "")

    return {
        "id": challenge["id"],
        "lab_id": challenge.get("lab_id", ""),
        "title": challenge["title"],
        "category": challenge["category"],
        "difficulty": challenge["difficulty"],
        "points": challenge["points"],
        "estimated_minutes": challenge.get("estimated_minutes", 15),
        "environment_type": challenge.get("environment_type", "browser"),
        "assessment_type": challenge["assessment_type"],
        "flag_mechanism": challenge["flag_mechanism"],
        "version": challenge.get("version", "1.0"),
        "description": challenge["description"],
        "initial_state": challenge.get("initial_state", ""),
        "objectives": challenge.get("objectives", []),
        "rules": challenge.get("rules", []),
        "resources": challenge.get("resources", []),
        "reset_instructions": challenge.get("reset_instructions", ""),
        "refs": challenge.get("refs", []),
        "hints": [{"index": i, "cost": h["cost"]} for i, h in enumerate(challenge["hints"])],
        "fixtures": challenge.get("fixtures", {}),
        "assessment": public_assessment,
    }
