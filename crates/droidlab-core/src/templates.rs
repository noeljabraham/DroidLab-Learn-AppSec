use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct CompetitionTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub duration_minutes: i64,
    pub mode: &'static str,
    pub scoring_mode: &'static str,
    pub min_team_size: i64,
    pub max_team_size: i64,
    pub first_blood_bonus: i64,
    pub wrong_penalty: i64,
    pub challenges: &'static [&'static str],
}

pub static TEMPLATES: &[CompetitionTemplate] = &[
    CompetitionTemplate {
        id: "beginner-ctf",
        name: "Template A — Beginner Android Security CTF",
        description: "60-minute individual browser-compatible event with guided hints.",
        duration_minutes: 60,
        mode: "individual",
        scoring_mode: "fixed",
        min_team_size: 1,
        max_team_size: 1,
        first_blood_bonus: 15,
        wrong_penalty: 0,
        challenges: &[
            "CTF-001", "CTF-002", "CTF-003", "CTF-004", "CTF-005", "CTF-006", "CTF-007", "CTF-008",
        ],
    },
    CompetitionTemplate {
        id: "college-ctf",
        name: "Template B — College Android Security Competition",
        description: "2-hour team competition (2-4 members) mixing browser and emulator challenges.",
        duration_minutes: 120,
        mode: "team",
        scoring_mode: "dynamic",
        min_team_size: 2,
        max_team_size: 4,
        first_blood_bonus: 25,
        wrong_penalty: 5,
        challenges: &[
            "CTF-001", "CTF-002", "CTF-003", "CTF-004", "CTF-005", "CTF-006", "CTF-007", "CTF-008",
        ],
    },
    CompetitionTemplate {
        id: "advanced-engineering",
        name: "Template C — Advanced Android Security Engineering",
        description: "4-hour secure coding, manifest hardening, and instructor-reviewed engineering.",
        duration_minutes: 240,
        mode: "individual",
        scoring_mode: "dynamic",
        min_team_size: 1,
        max_team_size: 1,
        first_blood_bonus: 35,
        wrong_penalty: 10,
        challenges: &["CTF-002", "CTF-003", "CTF-005", "CTF-007", "CTF-008"],
    },
    CompetitionTemplate {
        id: "mobile-forensics",
        name: "Template D — Mobile Digital Forensics Challenge",
        description: "2-hour synthetic evidence investigation, timeline reconstruction, and correlation.",
        duration_minutes: 120,
        mode: "individual",
        scoring_mode: "fixed",
        min_team_size: 1,
        max_team_size: 1,
        first_blood_bonus: 25,
        wrong_penalty: 0,
        challenges: &["CTF-004", "CTF-006", "CTF-008"],
    },
    CompetitionTemplate {
        id: "mobile-secops",
        name: "Template E — Mobile Security Operations Tournament",
        description: "3-hour team-based alert triage, containment, and incident response.",
        duration_minutes: 180,
        mode: "team",
        scoring_mode: "dynamic",
        min_team_size: 2,
        max_team_size: 4,
        first_blood_bonus: 30,
        wrong_penalty: 5,
        challenges: &["CTF-001", "CTF-004", "CTF-006", "CTF-008"],
    },
];

pub fn find_template(id: &str) -> Option<&'static CompetitionTemplate> {
    TEMPLATES.iter().find(|t| t.id == id)
}
