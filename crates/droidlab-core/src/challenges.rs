use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChallengeHint {
    pub index: usize,
    pub cost: i64,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChallengeAssessment {
    #[serde(default)]
    pub validation_type: String,
    #[serde(default)]
    pub simulator: String,
    #[serde(default)]
    pub objectives: Vec<String>,
    #[serde(default)]
    pub evidence_fields: Vec<String>,
    #[serde(default)]
    pub expected_evidence: HashMap<String, Value>,
    #[serde(default)]
    pub explanation: String,
    #[serde(default)]
    pub reference_solution: String,
    #[serde(default)]
    pub static_flag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Challenge {
    pub id: String,
    #[serde(default)]
    pub lab_id: String,
    pub title: String,
    pub category: String,
    pub difficulty: String,
    pub points: i64,
    #[serde(default = "default_minutes")]
    pub estimated_minutes: i64,
    #[serde(default = "default_env")]
    pub environment_type: String,
    pub assessment_type: String,
    pub flag_mechanism: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub initial_state: String,
    #[serde(default)]
    pub objectives: Vec<String>,
    #[serde(default)]
    pub rules: Vec<String>,
    #[serde(default)]
    pub resources: Vec<String>,
    #[serde(default)]
    pub reset_instructions: String,
    #[serde(default)]
    pub refs: Vec<String>,
    #[serde(default)]
    pub hints: Vec<ChallengeHint>,
    #[serde(default)]
    pub fixtures: HashMap<String, String>,
    #[serde(default)]
    pub assessment: ChallengeAssessment,
    #[serde(default)]
    pub path: String,
}

fn default_minutes() -> i64 {
    15
}
fn default_env() -> String {
    "browser".to_string()
}
fn default_version() -> String {
    "1.0".to_string()
}

pub fn load_all_challenges(root: &Path) -> Result<HashMap<String, Challenge>, String> {
    let mut map = HashMap::new();
    let id_re = Regex::new(r"^CTF-[0-9]{3,5}$").unwrap();
    let cdir = root.join("challenges");
    if cdir.is_dir() {
        for cat_entry in fs::read_dir(&cdir).map_err(|e| e.to_string())? {
            let cat_path = cat_entry.map_err(|e| e.to_string())?.path();
            if !cat_path.is_dir() {
                continue;
            }
            for ch_entry in fs::read_dir(&cat_path).map_err(|e| e.to_string())? {
                let pack_dir = ch_entry.map_err(|e| e.to_string())?.path();
                let meta_path = pack_dir.join("challenge.json");
                if !meta_path.is_file() {
                    continue;
                }
                let mut ch: Challenge = serde_json::from_str(
                    &fs::read_to_string(&meta_path).map_err(|e| e.to_string())?,
                )
                .map_err(|e| format!("{}: {e}", meta_path.display()))?;
                if !id_re.is_match(&ch.id) {
                    return Err(format!("Invalid challenge ID: {}", ch.id));
                }
                ch.description = fs::read_to_string(pack_dir.join("description.md"))
                    .map_err(|e| e.to_string())?
                    .trim()
                    .to_string();
                ch.hints = serde_json::from_str(
                    &fs::read_to_string(pack_dir.join("hints.json")).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                ch.assessment = serde_json::from_str(
                    &fs::read_to_string(pack_dir.join("assessment.json"))
                        .map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                let fix_dir = pack_dir.join("fixtures");
                if fix_dir.is_dir() {
                    for fp in fs::read_dir(&fix_dir).map_err(|e| e.to_string())? {
                        let p = fp.map_err(|e| e.to_string())?.path();
                        if p.is_file() {
                            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                                ch.fixtures.insert(
                                    name.to_string(),
                                    fs::read_to_string(&p).map_err(|e| e.to_string())?,
                                );
                            }
                        }
                    }
                }
                ch.path = pack_dir
                    .strip_prefix(root)
                    .unwrap_or(&pack_dir)
                    .to_string_lossy()
                    .to_string();
                map.insert(ch.id.clone(), ch);
            }
        }
    }

    let catalog = root.join("curriculum/ctf_catalog.json");
    if catalog.is_file() {
        let items: Vec<Challenge> = serde_json::from_str(
            &fs::read_to_string(&catalog).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        for item in items {
            map.entry(item.id.clone()).or_insert(item);
        }
    }
    Ok(map)
}

pub fn sanitize_for_public(ch: &Challenge, include_solution: bool) -> Value {
    let mut assess = serde_json::json!({
        "validation_type": ch.assessment.validation_type,
        "objectives": ch.assessment.objectives,
        "evidence_fields": ch.assessment.evidence_fields,
        "simulator": ch.assessment.simulator,
    });
    if include_solution {
        assess["explanation"] = Value::String(ch.assessment.explanation.clone());
        assess["reference_solution"] = Value::String(ch.assessment.reference_solution.clone());
    }
    let hints: Vec<Value> = ch
        .hints
        .iter()
        .enumerate()
        .map(|(i, h)| serde_json::json!({ "index": i, "cost": h.cost }))
        .collect();

    serde_json::json!({
        "id": ch.id,
        "lab_id": ch.lab_id,
        "title": ch.title,
        "category": ch.category,
        "difficulty": ch.difficulty,
        "points": ch.points,
        "estimated_minutes": ch.estimated_minutes,
        "environment_type": ch.environment_type,
        "assessment_type": ch.assessment_type,
        "flag_mechanism": ch.flag_mechanism,
        "version": ch.version,
        "description": ch.description,
        "initial_state": ch.initial_state,
        "objectives": ch.objectives,
        "rules": ch.rules,
        "resources": ch.resources,
        "reset_instructions": ch.reset_instructions,
        "refs": ch.refs,
        "hints": hints,
        "fixtures": ch.fixtures,
        "assessment": assess,
    })
}
