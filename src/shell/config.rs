//! Per-user application config, stored outside any database.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Absolute path of the last database that was opened successfully.
    pub last_database: Option<PathBuf>,
}

impl AppConfig {
    /// `<config dir>/bill-manager/config.json`, or `None` if the platform has no config dir.
    pub fn default_path() -> Option<PathBuf> {
        dirs::config_dir().map(|dir| dir.join("bill-manager").join("config.json"))
    }

    /// Loads the config. A missing, unreadable or invalid file gives the default config.
    pub fn load_from(path: &Path) -> Self {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                eprintln!("Warning: could not read config {}: {}", path.display(), e);
                return Self::default();
            }
        };
        serde_json::from_str(&text).unwrap_or_else(|e| {
            eprintln!("Warning: ignoring invalid config {}: {}", path.display(), e);
            Self::default()
        })
    }

    /// Saves the config, creating parent directories. Writes a temp file and
    /// renames it so a crash never leaves a half-written config.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Fresh, empty directory under the system temp dir.
    fn temp_dir() -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "bill-manager-config-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip() {
        let path = temp_dir().join("config.json");
        let config = AppConfig { last_database: Some(PathBuf::from("/data/2026.db")) };
        config.save_to(&path).unwrap();
        assert_eq!(AppConfig::load_from(&path), config);
    }

    #[test]
    fn missing_file_gives_default() {
        let path = temp_dir().join("config.json");
        assert_eq!(AppConfig::load_from(&path), AppConfig::default());
    }

    #[test]
    fn invalid_json_gives_default() {
        let path = temp_dir().join("config.json");
        fs::write(&path, "{ not json").unwrap();
        assert_eq!(AppConfig::load_from(&path), AppConfig::default());
    }

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let path = temp_dir().join("config.json");
        fs::write(&path, r#"{"future_setting": 1}"#).unwrap();
        assert_eq!(AppConfig::load_from(&path), AppConfig::default());
    }

    #[test]
    fn save_creates_missing_parent_dirs() {
        let path = temp_dir().join("a").join("b").join("config.json");
        AppConfig::default().save_to(&path).unwrap();
        assert!(path.is_file());
        assert!(!path.with_extension("json.tmp").exists());
    }
}
