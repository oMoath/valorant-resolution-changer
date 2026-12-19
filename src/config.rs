//! Settings file and log file, both kept in `%LOCALAPPDATA%\Valorant Resolution Changer`.
//!
//! The file format is the same `config.json` the Python version wrote, so
//! existing settings carry over: on first run, `config.json` is copied from
//! the old `%LOCALAPPDATA%\Valorant Res Changer` folder. Keys: `theme`,
//! `hotkey`, `native_res`, `stretched_res` and `custom_resolutions`.

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::{Map, Value};

use crate::APP_NAME;

/// Data folder name used before the app was renamed (the Python app).
const LEGACY_DIR_NAME: &str = "Valorant Res Changer";

/// The whole settings object. Unknown keys are kept when saving.
pub type Config = Map<String, Value>;

/// Folder for `config.json` and the log file.
///
/// `%LOCALAPPDATA%\Valorant Resolution Changer` when it can be created, otherwise
/// the folder of the executable.
pub fn app_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            let local = PathBuf::from(local);
            let path = local.join(APP_NAME);
            if fs::create_dir_all(&path).is_ok() {
                migrate_legacy_config(&local.join(LEGACY_DIR_NAME), &path);
                return path;
            }
        }
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."))
    })
}

/// Copies `config.json` from the pre-rename data folder when the new folder
/// has none yet. The old folder is left as it was.
fn migrate_legacy_config(legacy_dir: &Path, new_dir: &Path) {
    let old = legacy_dir.join("config.json");
    let new = new_dir.join("config.json");
    if !new.exists() && old.is_file() {
        let _ = fs::copy(&old, &new);
    }
}

pub fn config_path() -> PathBuf {
    app_dir().join("config.json")
}

pub fn log_path() -> PathBuf {
    app_dir().join("valorant-resolution-changer.log")
}

/// Appends a timestamped line to the log. Failures are ignored.
pub fn log_msg(msg: &str) {
    append_log(&log_path(), &crate::win::timestamp(), msg);
}

fn append_log(path: &Path, timestamp: &str, msg: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{timestamp} {msg}");
    }
}

/// Reads `config.json`. A missing, unreadable or invalid file gives an empty
/// config.
pub fn load_config() -> Config {
    load_from(&config_path())
}

/// Writes `config.json`. Failures are ignored.
pub fn save_config(config: &Config) {
    save_to(&config_path(), config);
}

/// Merges `updates` into the saved config, writes it, and returns the result.
pub fn update_config(updates: Config) -> Config {
    update_at(&config_path(), updates)
}

fn load_from(path: &Path) -> Config {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|value| match value {
            Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default()
}

fn save_to(path: &Path, config: &Config) {
    if let Ok(text) = serde_json::to_string_pretty(config) {
        let _ = fs::write(path, text);
    }
}

fn update_at(path: &Path, updates: Config) -> Config {
    let mut config = load_from(path);
    config.extend(updates);
    save_to(path, &config);
    config
}

/// Builds a one-key update for [`update_config`].
pub fn entry(key: &str, value: impl Into<Value>) -> Config {
    let mut map = Config::new();
    map.insert(key.to_owned(), value.into());
    map
}

/// A string setting, if present and a string.
pub fn get_str<'a>(config: &'a Config, key: &str) -> Option<&'a str> {
    config.get(key).and_then(Value::as_str)
}

/// A list-of-strings setting; non-string items are skipped.
pub fn get_string_list(config: &Config, key: &str) -> Vec<String> {
    config
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vrc-test-{}-{name}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        dir.join("config.json")
    }

    #[test]
    fn missing_or_invalid_file_gives_empty_config() {
        let path = temp_file("invalid");
        let _ = fs::remove_file(&path);
        assert!(load_from(&path).is_empty());

        fs::write(&path, "not json").ok();
        assert!(load_from(&path).is_empty());

        fs::write(&path, "[1, 2]").ok();
        assert!(load_from(&path).is_empty());
    }

    #[test]
    fn update_merges_and_keeps_other_keys() {
        let path = temp_file("merge");
        fs::write(&path, r#"{"theme": "light", "extra": 5}"#).ok();

        let cfg = update_at(&path, entry("hotkey", "F8"));
        assert_eq!(get_str(&cfg, "theme"), Some("light"));
        assert_eq!(get_str(&cfg, "hotkey"), Some("F8"));
        assert_eq!(cfg.get("extra"), Some(&Value::from(5)));

        let reloaded = load_from(&path);
        assert_eq!(reloaded, cfg);
        let text = fs::read_to_string(&path).unwrap_or_default();
        assert!(text.contains("\n  \"hotkey\": \"F8\""), "{text}");
    }

    #[test]
    fn migrates_legacy_config_once() {
        let base = temp_file("migrate").with_file_name("");
        let (old_dir, new_dir) = (base.join("old"), base.join("new"));
        let _ = fs::remove_dir_all(&new_dir);
        fs::create_dir_all(&old_dir).ok();
        fs::create_dir_all(&new_dir).ok();
        fs::write(old_dir.join("config.json"), r#"{"hotkey": "F8"}"#).ok();

        migrate_legacy_config(&old_dir, &new_dir);
        assert_eq!(
            get_str(&load_from(&new_dir.join("config.json")), "hotkey"),
            Some("F8")
        );

        // An existing new config is never overwritten.
        fs::write(old_dir.join("config.json"), r#"{"hotkey": "F2"}"#).ok();
        migrate_legacy_config(&old_dir, &new_dir);
        assert_eq!(
            get_str(&load_from(&new_dir.join("config.json")), "hotkey"),
            Some("F8")
        );
    }

    #[test]
    fn reads_string_lists() {
        let mut cfg = Config::new();
        cfg.insert(
            "custom_resolutions".into(),
            serde_json::json!(["1440x1080", 3, "1280x960"]),
        );
        assert_eq!(
            get_string_list(&cfg, "custom_resolutions"),
            vec!["1440x1080".to_owned(), "1280x960".to_owned()]
        );
        assert_eq!(get_string_list(&cfg, "missing"), Vec::<String>::new());
    }

    #[test]
    fn appends_log_lines() {
        let path = temp_file("log").with_file_name("test.log");
        let _ = fs::remove_file(&path);
        append_log(&path, "[t]", "first");
        append_log(&path, "[t]", "second");
        assert_eq!(
            fs::read_to_string(&path).unwrap_or_default(),
            "[t] first\n[t] second\n"
        );
    }
}
