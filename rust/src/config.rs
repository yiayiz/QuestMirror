use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AppConfig {
    pub last_ip: String,
    pub quality: String,
    pub view_mode: String,
    pub fps: i32,
    pub auto_start: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self { last_ip: String::new(), quality: "balanced".into(), view_mode: "eye169".into(), fps: 60, auto_start: false }
    }
}

impl AppConfig {
    pub fn sanitize(&mut self) {
        if !matches!(self.quality.as_str(), "smooth" | "balanced" | "high") {
            self.quality = "balanced".into();
        }
        if !matches!(self.view_mode.as_str(), "eye169" | "eye11" | "both") {
            self.view_mode = "eye169".into();
        }
        if self.fps != 30 && self.fps != 60 {
            self.fps = 60;
        }
    }
    pub fn load() -> Self {
        let path = data_dir().join("config.json");
        let mut cfg: AppConfig = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        cfg.sanitize();
        cfg
    }
    pub fn save(&self) {
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("config.json"), s);
        }
    }
    pub fn apply_auto_start(enable: bool) {
        unsafe {
            let mut key = HKEY::default();
            let sub = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
            if RegOpenKeyExW(HKEY_CURRENT_USER, sub, None, KEY_SET_VALUE, &mut key).ok().is_err() {
                return;
            }
            if enable {
                if let Ok(exe) = std::env::current_exe() {
                    let val = format!("\"{}\"", exe.display());
                    let wide: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
                    let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                    let _ = RegSetValueExW(key, w!("QuestMirror"), None, REG_SZ, Some(bytes));
                }
            } else {
                let _ = RegDeleteValueW(key, w!("QuestMirror"));
            }
            let _ = RegCloseKey(key);
        }
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        candidates.push(PathBuf::from(appdata).join("QuestMirror"));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join("QuestMirror"));
    }
    candidates.push(exe_dir().join("data"));
    for c in &candidates {
        if std::fs::create_dir_all(c).is_ok() {
            let probe = c.join(".write-test");
            if std::fs::write(&probe, "ok").is_ok() {
                let _ = std::fs::remove_file(&probe);
                return c.clone();
            }
        }
    }
    candidates.pop().unwrap()
}

pub fn now_hms() -> String {
    unsafe {
        let t = GetLocalTime();
        format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
    }
}

pub fn log_line(message: &str) {
    let line = format!("[{}] {}\r\n", now_hms(), message);
    let dir = data_dir().join("logs");
    let _ = std::fs::create_dir_all(&dir);
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("app.log")) {
        let _ = f.write_all(line.as_bytes());
    }
}
