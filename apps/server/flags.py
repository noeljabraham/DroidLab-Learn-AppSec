"""Flag generation, hashing, and constant-time verification for DroidLab CTF."""

import hashlib
import hmac
import os
import secrets
from functools import lru_cache


@lru_cache(maxsize=1)
def _server_secret() -> bytes:
    env_secret = os.getenv("CTF_FLAG_SECRET", "").strip()
    if len(env_secret) >= 32:
        return env_secret.encode("utf-8")
    # Ephemeral per-process fallback if not configured; never hardcode a static key.
    return secrets.token_bytes(32)


def digest_token(token: str) -> str:
    """Return SHA-256 hex digest of a bearer token or submitted flag."""
    return hashlib.sha256(token.encode("utf-8")).hexdigest()


def generate_competition_flag(
    competition_id: str,
    challenge_id: str,
    solver_key: str,
    prefix: str = "DROIDLAB",
) -> str:
    """Derive an unpredictable per-participant or per-team competition flag."""
    msg = f"{competition_id}:{challenge_id}:{solver_key}".encode("utf-8")
    tag = hmac.new(_server_secret(), msg, hashlib.sha256).hexdigest()[:20]
    return f"{prefix}{{{challenge_id.lower()}_{tag}}}"


def issue_completion_token(
    competition_id: str,
    challenge_id: str,
    solver_key: str,
    classification: str = "local_machine_verified",
) -> str:
    """Issue a signed completion token for automated/emulator challenges."""
    msg = f"token:{competition_id}:{challenge_id}:{solver_key}:{classification}".encode(
        "utf-8"
    )
    tag = hmac.new(_server_secret(), msg, hashlib.sha256).hexdigest()[:24]
    return f"DROIDLAB{{tok_{tag}}}"


def verify_flag_submission(
    submitted: str,
    *,
    competition_id: str,
    challenge_id: str,
    solver_key: str,
    flag_mechanism: str,
    static_flag: str = "",
    accepted_classifications: set[str] | None = None,
) -> tuple[bool, str]:
    """
    Verify a submitted flag in constant time.
    Returns (is_valid, matched_mechanism).
    """
    candidate = submitted.strip()
    if not candidate.startswith("DROIDLAB{") or not candidate.endswith("}"):
        return False, "invalid_format"

    if flag_mechanism == "per_participant" or flag_mechanism == "per_team":
        expected = generate_competition_flag(competition_id, challenge_id, solver_key)
        if hmac.compare_digest(candidate, expected):
            return True, flag_mechanism

    if flag_mechanism in ("completion_token", "auto_validated", "per_participant", "per_team"):
        for cls in accepted_classifications or {
            "server_verified",
            "local_machine_verified",
            "supervised_practical",
        }:
            tok = issue_completion_token(competition_id, challenge_id, solver_key, cls)
            if hmac.compare_digest(candidate, tok):
                return True, f"token:{cls}"

    if flag_mechanism == "static_practice" and static_flag:
        if hmac.compare_digest(candidate, static_flag):
            return True, "static_practice"

    return False, "mismatch"
