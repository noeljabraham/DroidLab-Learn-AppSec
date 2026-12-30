use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

pub static APPS: &[&str] = &[
    "CalcPlus",
    "VaultNotes",
    "PocketBank",
    "CampusConnect",
    "PhotoBox",
    "ChatSpace",
    "HealthRecord",
    "ShopEasy",
    "LocationMate",
    "SecureFiles",
    "DeviceCare",
    "Agent",
];

pub fn expected_output(lab_id: &str) -> Option<&'static str> {
    match lab_id {
        "LAB-007" => Some("Private draft • Draft 07"),
        "LAB-015" => Some("Region 7"),
        "LAB-021" => Some("Support export • Theme, Screen density"),
        "LAB-022" => Some("Stored keys • theme"),
        "LAB-024" => Some("A7 • CS7"),
        "LAB-054" => Some("Accepted quantities • 1, 2, 3, 4, 5"),
        "LAB-057" => Some("Public preview • New message"),
        "LAB-058" => Some("Diagnostic • 408"),
        "LAB-066" => Some("Matched calls • C8"),
        "LAB-085" => Some("Managed policy preview • 300 seconds"),
        "LAB-112" => Some("Private caption • Lake at dusk"),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabFixture {
    pub prompt: String,
    pub options: Vec<String>,
    pub target: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lab {
    pub id: String,
    pub module: String,
    pub title: String,
    pub level: String,
    pub minutes: i64,
    pub requires: Vec<String>,
    pub app: String,
    pub scene: String,
    pub theory: String,
    pub objective: String,
    pub question: String,
    pub choices: Vec<String>,
    pub answer: usize,
    pub version: String,
    pub configuration: String,
    pub initial: String,
    pub reset: String,
    pub tasks: Vec<String>,
    pub hints: Vec<String>,
    pub evidence: String,
    pub check: String,
    pub weights: Vec<i64>,
    pub standard: String,
    pub refs: Vec<String>,
    pub rubric: Vec<String>,
    pub pass: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixture: Option<LabFixture>,
}

pub fn load_labs(root: &Path) -> Result<Vec<Lab>, String> {
    let mut labs = Vec::new();
    let labs_dir = root.join("labs");
    for mod_entry in fs::read_dir(&labs_dir).map_err(|e| e.to_string())? {
        let mod_path = mod_entry.map_err(|e| e.to_string())?.path();
        if !mod_path.is_dir() {
            continue;
        }
        for lab_entry in fs::read_dir(&mod_path).map_err(|e| e.to_string())? {
            let lab_file = lab_entry.map_err(|e| e.to_string())?.path().join("lab.json");
            if lab_file.is_file() {
                let raw = fs::read_to_string(&lab_file).map_err(|e| e.to_string())?;
                let lab: Lab = serde_json::from_str(&raw)
                    .map_err(|e| format!("{}: {e}", lab_file.display()))?;
                labs.push(lab);
            }
        }
    }
    labs.sort_by(|a, b| a.id.cmp(&b.id));
    validate_labs(&labs)?;
    Ok(labs)
}

pub fn validate_labs(labs: &[Lab]) -> Result<(), String> {
    let id_re = Regex::new(r"^LAB-[0-9]{3,5}$").unwrap();
    let ref_re = Regex::new(r"^https://(developer\.android\.com|mas\.owasp\.org)/[\w/.-]+$").unwrap();
    let mut ids = HashSet::new();

    for l in labs {
        if !id_re.is_match(&l.id) || !ids.insert(l.id.clone()) {
            return Err(format!("Invalid or duplicate lab ID: {}", l.id));
        }
        if !APPS.contains(&l.app.as_str()) {
            return Err(format!("Unknown app in {}: {}", l.id, l.app));
        }
        if l.id == "LAB-001" && l.app != "CalcPlus" {
            return Err("LAB-001 must use CalcPlus".to_string());
        }
        if l.choices.len() != 2 || l.choices[0] == l.choices[1] || l.answer > 1 {
            return Err(format!("Invalid choices/answer in {}", l.id));
        }
        if l.weights.iter().sum::<i64>() != 100 {
            return Err(format!("Weights must sum to 100 in {}", l.id));
        }
        if !(1..=100).contains(&l.pass) || !(1..=240).contains(&l.minutes) {
            return Err(format!("Invalid pass or minutes in {}", l.id));
        }
        for r in &l.refs {
            if !ref_re.is_match(r) {
                return Err(format!("Disallowed ref URL in {}: {r}", l.id));
            }
        }
        if l.id != "LAB-001" {
            let f = l.fixture.as_ref().ok_or_else(|| format!("Missing fixture in {}", l.id))?;
            if f.options.len() != 3 || f.target >= 3 {
                return Err(format!("Invalid fixture in {}", l.id));
            }
        }
    }
    Ok(())
}

pub fn load_labs_map(root: &Path) -> Result<HashMap<String, Lab>, String> {
    let list = load_labs(root)?;
    Ok(list.into_iter().map(|l| (l.id.clone(), l)).collect())
}
