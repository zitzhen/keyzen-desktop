//! JSON-backed user settings.
//!
//! Storing plain JSON keeps the desktop client free of extra Qt modules and
//! makes `--isolated-settings` a matter of pointing at a temporary folder.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::client::{default_server_url, normalize_server_url};

pub const MAX_HISTORY: usize = 8;
pub const MIN_TIMEOUT: i32 = 3;
pub const MAX_TIMEOUT: i32 = 120;
pub const DEFAULT_TIMEOUT: i32 = 15;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SettingsData {
    #[serde(default = "default_server")]
    pub server_url: String,
    #[serde(default = "default_timeout")]
    pub timeout_seconds: i32,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_format")]
    pub export_format: String,
    #[serde(default)]
    pub history: Vec<String>,
}

fn default_server() -> String {
    default_server_url().to_string()
}

fn default_timeout() -> i32 {
    DEFAULT_TIMEOUT
}

fn default_theme() -> String {
    "system".to_string()
}

fn default_format() -> String {
    "armored".to_string()
}

impl Default for SettingsData {
    fn default() -> Self {
        SettingsData {
            server_url: default_server(),
            timeout_seconds: DEFAULT_TIMEOUT,
            theme: default_theme(),
            export_format: default_format(),
            history: Vec::new(),
        }
    }
}

impl SettingsData {
    /// Coerce values read from disk back into the documented ranges.
    pub fn sanitized(mut self) -> Self {
        self.server_url = normalize_server_url(&self.server_url)
            .unwrap_or_else(|_| default_server_url().to_string());
        self.timeout_seconds = self.timeout_seconds.clamp(MIN_TIMEOUT, MAX_TIMEOUT);
        if !matches!(self.theme.as_str(), "system" | "light" | "dark") {
            self.theme = default_theme();
        }
        if self.export_format != "binary" {
            self.export_format = default_format();
        }
        self.history.retain(|entry| !entry.trim().is_empty());
        self.history.truncate(MAX_HISTORY);
        self
    }

    /// Move `query` to the front of the recent-search list.
    pub fn record_search(&mut self, query: &str) {
        let entry = query.trim();
        if entry.is_empty() {
            return;
        }
        self.history.retain(|item| item != entry);
        self.history.insert(0, entry.to_string());
        self.history.truncate(MAX_HISTORY);
    }
}

pub fn settings_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir).join("keyzen-desktop");
        }
    }
    if cfg!(target_os = "windows") {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("Keyzen Desktop");
        }
    }
    if cfg!(target_os = "macos") {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library/Application Support/Keyzen Desktop");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config/keyzen-desktop");
    }
    PathBuf::from(".keyzen-desktop")
}

pub fn settings_file() -> PathBuf {
    settings_dir().join("settings.json")
}

pub fn isolated_settings_file() -> PathBuf {
    std::env::temp_dir()
        .join(format!("keyzen-desktop-isolated-{}", std::process::id()))
        .join("settings.json")
}

pub fn load_from(path: &Path) -> SettingsData {
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<SettingsData>(&text) {
            Ok(data) => data.sanitized(),
            Err(_) => SettingsData::default(),
        },
        Err(_) => SettingsData::default(),
    }
}

pub fn save_to(path: &Path, data: &SettingsData) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Could not create settings folder: {e}"))?;
    }
    let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Could not write settings: {e}"))?;
    replace_file(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Could not save settings: {e}")
    })
}

#[cfg(not(target_os = "windows"))]
fn replace_file(tmp: &Path, path: &Path) -> std::io::Result<()> {
    fs::rename(tmp, path)
}

#[cfg(target_os = "windows")]
fn replace_file(tmp: &Path, path: &Path) -> std::io::Result<()> {
    // Windows does not always replace an existing destination with rename.
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_sanitizing() {
        let data = SettingsData {
            server_url: "not a url".into(),
            timeout_seconds: 500,
            theme: "neon".into(),
            export_format: "zip".into(),
            history: vec!["".into(), "alice".into()],
        }
        .sanitized();
        assert_eq!(data.server_url, default_server_url());
        assert_eq!(data.timeout_seconds, MAX_TIMEOUT);
        assert_eq!(data.theme, "system");
        assert_eq!(data.export_format, "armored");
        assert_eq!(data.history, vec!["alice"]);
    }

    #[test]
    fn history_is_deduplicated_and_capped() {
        let mut data = SettingsData::default();
        for i in 0..12 {
            data.record_search(&format!("query-{i}"));
        }
        data.record_search("query-5");
        assert_eq!(data.history.len(), MAX_HISTORY);
        assert_eq!(data.history[0], "query-5");
        assert_eq!(data.history.iter().filter(|q| *q == "query-5").count(), 1);
    }

    #[test]
    fn round_trip_to_disk() {
        let dir = std::env::temp_dir().join(format!("kz-settings-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        let mut data = SettingsData::default();
        data.server_url = "http://127.0.0.1:8765".into();
        data.record_search("keyzen");
        save_to(&path, &data).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.server_url, "http://127.0.0.1:8765");
        assert_eq!(loaded.history, vec!["keyzen"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn saving_replaces_an_existing_settings_file() {
        let dir = std::env::temp_dir().join(format!("kz-settings-replace-{}", std::process::id()));
        let path = dir.join("settings.json");
        let mut data = SettingsData::default();
        save_to(&path, &data).unwrap();
        data.theme = "dark".into();
        save_to(&path, &data).unwrap();
        assert_eq!(load_from(&path).theme, "dark");
        assert!(!path.with_extension("json.tmp").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
