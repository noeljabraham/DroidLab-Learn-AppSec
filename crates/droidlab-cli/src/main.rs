use droidlab_core::challenges::{load_all_challenges, sanitize_for_public, Challenge, ChallengeAssessment, ChallengeHint};
use droidlab_core::labs::{expected_output, load_labs, APPS};
use droidlab_core::scoring::difficulty_points;
use regex::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    if let Ok(r) = std::env::var("DROIDLAB_ROOT") {
        return PathBuf::from(r);
    }
    let cwd = std::env::current_dir().expect("cwd");
    if cwd.join("labs").is_dir() {
        cwd
    } else {
        cwd.parent().unwrap_or(&cwd).to_path_buf()
    }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    Ok(hex::encode(hasher.finalize()))
}

fn cmd_validate(root: &Path) -> Result<(), String> {
    let labs = load_labs(root)?;
    if labs.len() < 120 {
        return Err(format!("Expected 120 labs, found {}", labs.len()));
    }

    // Write apps/web/public/labs.json
    fs::write(
        root.join("apps/web/public/labs.json"),
        serde_json::to_string(&labs).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    // Write android/src/main/assets/cases.json
    let mut cases = BTreeMap::new();
    let mut expected = BTreeMap::new();
    for l in &labs {
        let mut obj = serde_json::Map::new();
        obj.insert("app".into(), Value::String(l.app.clone()));
        obj.insert("scene".into(), Value::String(l.scene.clone()));
        obj.insert("choices".into(), serde_json::to_value(&l.choices).unwrap());
        if let Some(f) = &l.fixture {
            obj.insert("fixture".into(), serde_json::to_value(f).unwrap());
        }
        cases.insert(l.id.clone(), Value::Object(obj));
        expected.insert(l.id.clone(), Value::from(l.answer));
    }
    fs::write(
        root.join("android/src/main/assets/cases.json"),
        serde_json::to_string(&cases).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        root.join("android/src/androidTest/assets/expected.json"),
        serde_json::to_string(&expected).unwrap(),
    )
    .map_err(|e| e.to_string())?;

    let verified: HashMap<String, String> = serde_json::from_str(
        &fs::read_to_string(root.join("curriculum/verified.json")).unwrap_or_else(|_| "{}".into()),
    )
    .unwrap_or_default();

    let mut lines = vec![
        "# Laboratory coverage".to_string(),
        String::new(),
        "All entries have validated declarative fixtures. Decision cases are introductory simulations. A passing case does not verify implementation of the named coding task or project.".to_string(),
        String::new(),
        "ID | Module | Title | App | Prerequisites | Assessment and verification".to_string(),
        "---|---|---|---|---|---".to_string(),
    ];

    for l in &labs {
        let mut status = "Definition validated, interaction unverified".to_string();
        if let Some(vhash) = verified.get(&l.id) {
            if !vhash.is_empty() {
                status = if l.id == "LAB-001" {
                    "Live Android Settings, arithmetic, reset, browser simulation and XP tested".to_string()
                } else {
                    let mut s = "Browser rule and Android case UI tested (simulation)".to_string();
                    if expected_output(&l.id).is_some() {
                        s.push_str(" + native synthetic output verified");
                    }
                    s
                };
                if matches!(
                    l.id.as_str(),
                    "LAB-035" | "LAB-054" | "LAB-057" | "LAB-058" | "LAB-060" | "LAB-097"
                ) {
                    status.push_str(" + separate Kotlin workbook");
                }
                if l.module == "Capstone projects" {
                    status.push_str(" + written rubric, project review pending");
                }
            }
        }
        let reqs = if l.requires.is_empty() {
            "None".to_string()
        } else {
            l.requires.join(", ")
        };
        lines.push(format!(
            "{} | {} | {} | {} | {} | {}",
            l.id, l.module, l.title, l.app, reqs, status
        ));
    }
    fs::write(root.join("docs/COVERAGE.md"), lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    println!("{} validated", labs.len());
    Ok(())
}

fn cmd_build_ctf(root: &Path) -> Result<(), String> {
    let labs = load_labs(root)?;
    let ref_chals = load_all_challenges(root)?;
    let mut used_labs = HashSet::new();
    let mut server_list: Vec<Challenge> = Vec::new();
    let mut public_list: Vec<Value> = Vec::new();

    let mut ref_ids: Vec<String> = ref_chals.keys().cloned().collect();
    ref_ids.sort();
    for cid in ref_ids {
        if cid.starts_with("CTF-00") && cid.len() == 7 {
            let ch = &ref_chals[&cid];
            if !ch.lab_id.is_empty() {
                used_labs.insert(ch.lab_id.clone());
            }
            public_list.push(sanitize_for_public(ch, false));
            server_list.push(ch.clone());
        }
    }

    let mut next_num = 9usize;
    for lab in &labs {
        if used_labs.contains(&lab.id) {
            continue;
        }
        let cid = format!("CTF-{next_num:03}");
        next_num += 1;
        let diff = match lab.level.as_str() {
            "Beginner" => "Beginner",
            "Intermediate" => "Medium",
            "Advanced" => "Hard",
            _ => "Easy",
        };
        let pts = difficulty_points(diff);
        let sim = match lab.module.as_str() {
            "Permissions and privacy" => "permission-manager",
            "Secure data storage" => "storage-explorer",
            "Authentication and identity" => "session-simulator",
            "Network security" => "network-config",
            "Mobile digital forensics" => "timeline-explorer",
            "Mobile threats and incident response" | "Capstone projects" => "incident-simulator",
            "Enterprise mobile security" => "compliance-simulator",
            "Android security engineering" => "code-workbook",
            "Mobile security operations" => "secops-console",
            _ => "manifest-editor",
        };
        let assess_type = if lab.id == "LAB-001" {
            "genuine_android_practical"
        } else if matches!(
            lab.module.as_str(),
            "Mobile digital forensics" | "Mobile threats and incident response"
        ) {
            "prepared_evidence"
        } else if matches!(
            lab.id.as_str(),
            "LAB-035" | "LAB-054" | "LAB-057" | "LAB-058" | "LAB-060" | "LAB-097"
        ) {
            "secure_coding"
        } else if lab.module == "Capstone projects" {
            "instructor_reviewed"
        } else {
            "browser_simulation"
        };

        let mut hints: Vec<ChallengeHint> = lab
            .hints
            .iter()
            .take(3)
            .enumerate()
            .map(|(i, h)| ChallengeHint {
                index: i,
                cost: ((i as i64) + 1) * (pts / 10).max(5),
                text: h.clone(),
            })
            .collect();
        while hints.len() < 3 {
            let idx = hints.len();
            hints.push(ChallengeHint {
                index: idx,
                cost: ((idx as i64) + 1) * (pts / 10).max(5),
                text: format!("Review {} guidance for {}.", lab.standard, lab.app),
            });
        }

        let mut expected_ev = HashMap::new();
        let mut fixtures = HashMap::new();
        if let Some(f) = &lab.fixture {
            expected_ev.insert("fixture_target".to_string(), Value::from(f.target));
            expected_ev.insert("decision_answer".to_string(), Value::from(lab.answer));
            fixtures.insert(
                "fixture".to_string(),
                serde_json::to_string_pretty(f).unwrap(),
            );
        } else {
            expected_ev.insert("calc_ok".to_string(), Value::Bool(true));
        }

        let ch = Challenge {
            id: cid,
            lab_id: lab.id.clone(),
            title: format!("{} (CTF)", lab.title),
            category: lab.module.clone(),
            difficulty: diff.to_string(),
            points: pts,
            estimated_minutes: lab.minutes,
            environment_type: if lab.id == "LAB-001" {
                "emulator_or_browser".to_string()
            } else {
                "browser".to_string()
            },
            assessment_type: assess_type.to_string(),
            flag_mechanism: "per_participant".to_string(),
            version: lab.version.clone(),
            description: format!("{}\n\nObjective: {}", lab.scene, lab.objective),
            initial_state: lab.initial.clone(),
            objectives: lab.tasks.clone(),
            rules: vec![
                format!("Aligned with {}.", lab.standard),
                "Use synthetic DroidLab data only.".to_string(),
            ],
            resources: vec![format!("{} training workspace", lab.app), sim.to_string()],
            reset_instructions: lab.reset.clone(),
            refs: lab.refs.clone(),
            hints,
            fixtures,
            assessment: ChallengeAssessment {
                validation_type: "fixture_and_decision".to_string(),
                simulator: sim.to_string(),
                objectives: lab.tasks.clone(),
                evidence_fields: expected_ev.keys().cloned().collect(),
                expected_evidence: expected_ev,
                explanation: lab.theory.clone(),
                reference_solution: format!(
                    "Select target option {} and answer {}.",
                    lab.fixture.as_ref().map(|f| f.target).unwrap_or(0),
                    lab.answer
                ),
                static_flag: String::new(),
            },
            path: String::new(),
        };
        public_list.push(sanitize_for_public(&ch, false));
        server_list.push(ch);
    }

    fs::write(
        root.join("apps/web/public/challenges.json"),
        serde_json::to_string_pretty(&public_list).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        root.join("curriculum/ctf_catalog.json"),
        serde_json::to_string_pretty(&server_list).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    println!("Generated {} public CTF challenges", public_list.len());
    Ok(())
}

fn cmd_check_docs(root: &Path) -> Result<(), String> {
    let required = [
        "README",
        "ARCHITECTURE",
        "IMPLEMENTATION_PLAN",
        "PROGRESS",
        "CURRICULUM",
        "SECURITY",
        "TESTING",
        "DEVELOPMENT_HANDOFF",
        "CONTENT-LICENSE",
        "THIRD_PARTY_NOTICES",
        "CONTRIBUTING",
        "CODE_OF_CONDUCT",
        "GOVERNANCE",
        "CHANGELOG",
        "CONTRIBUTORS",
    ];
    for name in required {
        let p = root.join(format!("{name}.md"));
        let txt = fs::read_to_string(&p).map_err(|_| format!("Missing {}", p.display()))?;
        if txt.trim().is_empty() {
            return Err(format!("Empty doc {}", p.display()));
        }
    }
    let link_re = Regex::new(r"\]\(([^)]+)\)").unwrap();
    for dir in [root.to_path_buf(), root.join("docs")] {
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let p = entry.map_err(|e| e.to_string())?.path();
            if p.extension().and_then(|s| s.to_str()) == Some("md") {
                let txt = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                for cap in link_re.captures_iter(&txt) {
                    let url = &cap[1];
                    if !url.starts_with("https://")
                        && !url.starts_with("http://")
                        && !url.starts_with('#')
                    {
                        let target = p.parent().unwrap().join(url.split('#').next().unwrap());
                        if !target.exists() {
                            return Err(format!("Broken link in {}: {url}", p.display()));
                        }
                    }
                }
            }
        }
    }
    println!("Documentation files and local links present");
    Ok(())
}

fn cmd_seal(root: &Path) -> Result<(), String> {
    let state = root.join(".state");
    fs::create_dir_all(&state).map_err(|e| e.to_string())?;
    let mut map = BTreeMap::new();
    for app in APPS {
        let dir = root
            .join("android/build/outputs/apk")
            .join(app.to_lowercase())
            .join("debug");
        if dir.is_dir() {
            for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
                let p = entry.map_err(|e| e.to_string())?.path();
                if p.extension().and_then(|s| s.to_str()) == Some("apk") {
                    map.insert((*app).to_string(), sha256_file(&p)?);
                    break;
                }
            }
        }
    }
    fs::write(
        state.join("apk.json"),
        serde_json::to_string(&map).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    println!("Sealed {} APKs", map.len());
    Ok(())
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_else(|| "validate".to_string());
    let root = repo_root();
    let res = match arg.as_str() {
        "validate" => cmd_validate(&root),
        "build-ctf" => cmd_build_ctf(&root),
        "check-docs" => cmd_check_docs(&root),
        "seal" => cmd_seal(&root),
        other => Err(format!("Unknown command: {other}. Use validate|build-ctf|check-docs|seal")),
    };
    if let Err(e) = res {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
