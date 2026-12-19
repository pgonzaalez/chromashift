use crate::models::AppConfig;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config: {0}")]
    Read(#[from] std::io::Error),
    #[error("failed to parse config JSON: {0}")]
    Parse(#[from] serde_json::Error),
}

pub fn config_file_path(config_dir: &Path) -> PathBuf {
    config_dir.join("chromashift.json")
}

pub fn load_from_path(path: &Path) -> Result<AppConfig, ConfigError> {
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let raw = fs::read_to_string(path)?;
    let parsed: AppConfig = serde_json::from_str(&raw)?;
    Ok(parsed.sanitize())
}

pub fn save_to_path(path: &Path, config: &AppConfig) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let sanitized = config.clone().sanitize();
    let json = serde_json::to_string_pretty(&sanitized)?;
    fs::write(path, json)?;
    Ok(())
}

pub fn load_or_default(config_dir: &Path) -> AppConfig {
    let path = config_file_path(config_dir);
    load_from_path(&path).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppConfig, ColorAdjustments, ColorProfile};

    #[test]
    fn missing_file_returns_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing.json");
        let loaded = load_from_path(&path).unwrap();
        assert_eq!(loaded.profiles.len(), AppConfig::default().profiles.len());
        assert!(loaded.settings.restore_on_exit);
        assert!(loaded.settings.minimize_to_tray);
    }

    #[test]
    fn missing_minimize_to_tray_defaults_to_true() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.json");
        std::fs::write(
            &path,
            r#"{
              "profiles": [],
              "appRules": [],
              "hotkeys": [],
              "settings": {
                "autoSwitch": true,
                "startWithWindows": false,
                "restoreOnExit": true,
                "defaultProfileId": "default"
              }
            }"#,
        )
        .unwrap();
        let loaded = load_from_path(&path).unwrap();
        assert!(loaded.settings.minimize_to_tray);
    }

    #[test]
    fn round_trip_persists_profiles_and_rules() {
        let dir = tempfile::tempdir().unwrap();
        let path = config_file_path(dir.path());
        let mut config = AppConfig::default();
        config.profiles.push(ColorProfile::new(
            "custom",
            "Custom",
            ColorAdjustments {
                brightness: 0.9,
                temperature: 5000,
                ..ColorAdjustments::default()
            },
        ));
        config.app_rules.push(crate::models::AppRule {
            id: "rule-1".into(),
            executable: "cs2.exe".into(),
            profile_id: "gaming".into(),
        });
        save_to_path(&path, &config).unwrap();

        let loaded = load_from_path(&path).unwrap();
        assert!(loaded.profile_by_id("custom").is_some());
        assert_eq!(loaded.app_rules.len(), 1);
        assert_eq!(loaded.app_rules[0].executable, "cs2.exe");
        let custom = loaded.profile_by_id("custom").unwrap();
        assert!((custom.adjustments.brightness - 0.9).abs() < f32::EPSILON);
        assert_eq!(custom.adjustments.temperature, 5000);
    }

    #[test]
    fn sanitize_drops_rules_for_unknown_profiles() {
        let dir = tempfile::tempdir().unwrap();
        let path = config_file_path(dir.path());
        let mut config = AppConfig::default();
        config.app_rules.push(crate::models::AppRule {
            id: "bad".into(),
            executable: "game.exe".into(),
            profile_id: "does-not-exist".into(),
        });
        save_to_path(&path, &config).unwrap();
        let loaded = load_from_path(&path).unwrap();
        assert!(loaded.app_rules.is_empty());
    }
}
