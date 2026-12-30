use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

static EPHEMERAL_SECRET: OnceLock<[u8; 32]> = OnceLock::new();

fn server_secret() -> Vec<u8> {
    if let Ok(val) = std::env::var("CTF_FLAG_SECRET") {
        let trimmed = val.trim();
        if trimmed.len() >= 32 {
            return trimmed.as_bytes().to_vec();
        }
    }
    EPHEMERAL_SECRET
        .get_or_init(|| {
            let mut buf = [0u8; 32];
            rand::rng().fill_bytes(&mut buf);
            buf
        })
        .to_vec()
}

/// SHA-256 hex digest of a bearer token or submitted flag.
pub fn digest_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Constant-time string comparison.
pub fn ct_eq(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

/// Derive an unpredictable per-participant or per-team competition flag.
pub fn generate_competition_flag(
    competition_id: &str,
    challenge_id: &str,
    solver_key: &str,
) -> String {
    let secret = server_secret();
    let mut mac = HmacSha256::new_from_slice(&secret).expect("HMAC key");
    mac.update(format!("{competition_id}:{challenge_id}:{solver_key}").as_bytes());
    let tag = &hex::encode(mac.finalize().into_bytes())[..20];
    format!("DROIDLAB{{{}_{}}}", challenge_id.to_lowercase(), tag)
}

/// Issue a signed completion token for automated/emulator challenges.
pub fn issue_completion_token(
    competition_id: &str,
    challenge_id: &str,
    solver_key: &str,
    classification: &str,
) -> String {
    let secret = server_secret();
    let mut mac = HmacSha256::new_from_slice(&secret).expect("HMAC key");
    mac.update(
        format!("token:{competition_id}:{challenge_id}:{solver_key}:{classification}").as_bytes(),
    );
    let tag = &hex::encode(mac.finalize().into_bytes())[..24];
    format!("DROIDLAB{{tok_{tag}}}")
}

/// Verify a submitted flag in constant time.
pub fn verify_flag_submission(
    submitted: &str,
    competition_id: &str,
    challenge_id: &str,
    solver_key: &str,
    flag_mechanism: &str,
    static_flag: &str,
    accepted_classifications: &[String],
) -> (bool, String) {
    let candidate = submitted.trim();
    if !candidate.starts_with("DROIDLAB{") || !candidate.ends_with('}') {
        return (false, "invalid_format".to_string());
    }

    if flag_mechanism == "per_participant" || flag_mechanism == "per_team" {
        let expected = generate_competition_flag(competition_id, challenge_id, solver_key);
        if ct_eq(candidate, &expected) {
            return (true, flag_mechanism.to_string());
        }
    }

    if matches!(
        flag_mechanism,
        "completion_token" | "auto_validated" | "per_participant" | "per_team"
    ) {
        for cls in accepted_classifications {
            let tok = issue_completion_token(competition_id, challenge_id, solver_key, cls);
            if ct_eq(candidate, &tok) {
                return (true, format!("token:{cls}"));
            }
        }
    }

    if flag_mechanism == "static_practice" && !static_flag.is_empty() && ct_eq(candidate, static_flag)
    {
        return (true, "static_practice".to_string());
    }

    (false, "mismatch".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_roundtrip_and_isolation() {
        let f1 = generate_competition_flag("comp-1", "CTF-002", "p-alice");
        let f2 = generate_competition_flag("comp-1", "CTF-002", "p-bob");
        assert!(f1.starts_with("DROIDLAB{"));
        assert_ne!(f1, f2);
        let (ok, _) = verify_flag_submission(
            &f1,
            "comp-1",
            "CTF-002",
            "p-alice",
            "per_participant",
            "",
            &[],
        );
        assert!(ok);
        let (cross, _) = verify_flag_submission(
            &f2,
            "comp-1",
            "CTF-002",
            "p-alice",
            "per_participant",
            "",
            &[],
        );
        assert!(!cross);
    }
}
