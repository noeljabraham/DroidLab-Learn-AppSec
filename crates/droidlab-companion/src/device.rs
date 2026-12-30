use droidlab_core::labs::{expected_output, Lab, APPS};
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const AVD_NAME: &str = "DroidLab_Studio";
pub const SERIAL: &str = "emulator-5680";
pub static PERMS: &[&str] = &[
    "CAMERA",
    "RECORD_AUDIO",
    "READ_CONTACTS",
    "ACCESS_COARSE_LOCATION",
];

pub struct DeviceEnv {
    pub root: PathBuf,
    pub sdk: PathBuf,
    pub avd: PathBuf,
    pub state: PathBuf,
}

impl DeviceEnv {
    pub fn new(root: PathBuf) -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let default_sdk = if cfg!(target_os = "macos") {
            PathBuf::from(&home).join("Library/Android/sdk")
        } else if cfg!(target_os = "windows") {
            PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or(home)).join("Android/Sdk")
        } else {
            PathBuf::from(&home).join("Android/Sdk")
        };
        let sdk = std::env::var("ANDROID_HOME")
            .or_else(|_| std::env::var("ANDROID_SDK_ROOT"))
            .map(PathBuf::from)
            .unwrap_or(default_sdk);
        let avd = root.join(".avd");
        let state = root.join(".state");
        let _ = fs::create_dir_all(&state);
        Self {
            root,
            sdk,
            avd,
            state,
        }
    }

    pub fn adb_bin(&self) -> PathBuf {
        let ext = if cfg!(target_os = "windows") { ".exe" } else { "" };
        self.sdk.join("platform-tools").join(format!("adb{ext}"))
    }

    pub fn emu_bin(&self) -> PathBuf {
        let ext = if cfg!(target_os = "windows") { ".exe" } else { "" };
        self.sdk.join("emulator").join(format!("emulator{ext}"))
    }

    pub fn manager_bin(&self) -> PathBuf {
        let ext = if cfg!(target_os = "windows") { ".bat" } else { "" };
        self.sdk
            .join("cmdline-tools/latest/bin")
            .join(format!("avdmanager{ext}"))
    }

    pub fn run_cmd(&self, bin: &Path, args: &[&str]) -> Result<String, String> {
        let out = Command::new(bin)
            .args(args)
            .env("ANDROID_HOME", &self.sdk)
            .env("ANDROID_AVD_HOME", &self.avd)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let msg = if err.trim().is_empty() {
                String::from_utf8_lossy(&out.stdout).to_string()
            } else {
                err.to_string()
            };
            return Err(msg.trim().to_string());
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    pub fn identity(&self) -> bool {
        let Ok(name_out) = self.run_cmd(&self.adb_bin(), &["-s", SERIAL, "emu", "avd", "name"]) else {
            return false;
        };
        if name_out.lines().next().unwrap_or("") != AVD_NAME {
            return false;
        }
        if !self.avd.join(format!("{AVD_NAME}.ini")).is_file() {
            return false;
        }
        let Ok(path_out) = self.run_cmd(&self.adb_bin(), &["-s", SERIAL, "emu", "avd", "path"]) else {
            return false;
        };
        let actual = Path::new(path_out.lines().next().unwrap_or("")).canonicalize().ok();
        let expected = self.avd.join(format!("{AVD_NAME}.avd")).canonicalize().ok();
        actual.is_some() && actual == expected
    }

    pub fn adb(&self, args: &[&str]) -> Result<String, String> {
        if !self.identity() {
            return Err("Training emulator identity mismatch".into());
        }
        let mut full = vec!["-s", SERIAL];
        full.extend_from_slice(args);
        self.run_cmd(&self.adb_bin(), &full)
    }

    pub fn shell(&self, args: &[&str]) -> Result<String, String> {
        let mut full = vec!["shell"];
        full.extend_from_slice(args);
        self.adb(&full)
    }

    pub fn ready(&self) -> bool {
        if !self.avd.join(format!("{AVD_NAME}.ini")).is_file() {
            return false;
        }
        self.shell(&["getprop", "sys.boot_completed"])
            .map(|s| s == "1")
            .unwrap_or(false)
    }

    pub fn health(&self) -> Value {
        let accel = self
            .run_cmd(&self.emu_bin(), &["-accel-check"])
            .ok()
            .and_then(|s| s.lines().nth(2).map(|l| l.to_string()))
            .unwrap_or_else(|| "Unavailable".into());
        let active = fs::read_to_string(self.state.join("active")).unwrap_or_default();
        json!({
            "sdk": self.adb_bin().is_file() && self.emu_bin().is_file() && self.manager_bin().is_file(),
            "images": Vec::<String>::new(),
            "acceleration": accel,
            "os": std::env::consts::OS,
            "ready": self.ready(),
            "active": active,
        })
    }

    pub fn boot(&self, enhanced: bool) -> Result<(), String> {
        if self.ready() {
            return Ok(());
        }
        fs::create_dir_all(&self.avd).map_err(|e| e.to_string())?;
        let mem = if enhanced { "4096" } else { "3072" };
        let log_file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.avd.join("log"))
            .map_err(|e| e.to_string())?;
        let log_err = log_file.try_clone().map_err(|e| e.to_string())?;
        let mut args = vec![
            "-avd", AVD_NAME, "-port", "5680", "-memory", mem, "-no-snapshot", "-no-audio",
        ];
        if std::env::var("DROIDLAB_HEADLESS").is_ok() {
            args.push("-no-window");
        }
        Command::new(self.emu_bin())
            .args(&args)
            .env("ANDROID_HOME", &self.sdk)
            .env("ANDROID_AVD_HOME", &self.avd)
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_err))
            .spawn()
            .map_err(|e| e.to_string())?;

        for _ in 0..120 {
            if self.ready() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        Err("Boot failed. Check port 5680 and .avd/log, then retry.".into())
    }

    pub fn package(&self, lab: &Lab) -> Result<String, String> {
        if !APPS.contains(&lab.app.as_str()) {
            return Err("Unapproved package".into());
        }
        Ok(format!("academy.droidlab.{}", lab.app.to_lowercase()))
    }

    pub fn apk(&self, app: &str) -> Result<Option<PathBuf>, String> {
        if !APPS.contains(&app) {
            return Err("Unapproved package".into());
        }
        let dir = self
            .root
            .join("android/build/outputs/apk")
            .join(app.to_lowercase())
            .join("debug");
        if !dir.is_dir() {
            return Ok(None);
        }
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let p = entry.map_err(|e| e.to_string())?.path();
            if p.extension().and_then(|s| s.to_str()) == Some("apk") {
                return Ok(Some(p));
            }
        }
        Ok(None)
    }

    pub fn launch(&self, lab: &Lab) -> Result<(), String> {
        let pkg = self.package(lab)?;
        let comp = format!("{pkg}/academy.droidlab.MainActivity");
        self.shell(&["am", "start", "-n", &comp, "--es", "lab", &lab.id])?;
        Ok(())
    }

    pub fn prepare(&self, lab: &Lab) -> Result<(), String> {
        let path = self
            .apk(&lab.app)?
            .ok_or_else(|| "Build and seal the training APK first.".to_string())?;
        let seals: HashMap<String, String> = fs::read_to_string(self.state.join("apk.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        let digest = hex::encode(Sha256::digest(&bytes));
        if seals.get(&lab.app).map(|s| s != &digest).unwrap_or(true) {
            return Err("Build and seal the training APK first.".into());
        }
        self.boot(false)?;
        let _ = fs::write(self.state.join("active"), "");
        let pkg = self.package(lab)?;
        let inst = self.adb(&["install", "-r", &path.to_string_lossy()])?;
        let clr = self.shell(&["pm", "clear", &pkg])?;
        if !inst.contains("Success") || !clr.contains("Success") {
            return Err("Install or reset failed".into());
        }
        if lab.id == "LAB-001" {
            for p in PERMS {
                let perm = format!("android.permission.{p}");
                self.shell(&["pm", "grant", &pkg, &perm])?;
            }
        }
        self.launch(lab)?;
        let _ = fs::write(self.state.join("active"), &lab.id);
        Ok(())
    }

    pub fn evidence(&self, lab: &Lab) -> Result<Vec<bool>, String> {
        let active = fs::read_to_string(self.state.join("active")).unwrap_or_default();
        if active != lab.id {
            return Err("Prepare this lab first.".into());
        }
        let pkg = self.package(lab)?;
        let calc = lab.id == "LAB-001";
        let marker_file = if calc { "files/solved" } else { "files/decision" };
        let marker = self.shell(&["run-as", &pkg, "cat", marker_file]).unwrap_or_default();
        if calc {
            let info = self.shell(&["dumpsys", "package", &pkg])?;
            let mut res = Vec::new();
            for p in PERMS {
                let re = Regex::new(&format!(r"android\.permission\.{p}: granted=(true|false)")).unwrap();
                let cap = re
                    .captures(&info)
                    .ok_or_else(|| "Permission evidence unavailable.".to_string())?;
                res.push(&cap[1] == "false");
            }
            res.push(marker == "ok");
            return Ok(res);
        }
        let parts: Vec<&str> = marker.split(':').collect();
        if parts.len() != 3 || parts[0] != lab.id {
            return Ok(vec![false, false]);
        }
        let mut fixture_ok = lab
            .fixture
            .as_ref()
            .map(|f| parts[1] == f.target.to_string())
            .unwrap_or(false);
        if fixture_ok {
            if let Some(exp) = expected_output(&lab.id) {
                let actual = self.shell(&["run-as", &pkg, "cat", "files/result"]).unwrap_or_default();
                fixture_ok = actual == exp;
            }
        }
        Ok(vec![fixture_ok, parts[2] == lab.answer.to_string()])
    }
}
