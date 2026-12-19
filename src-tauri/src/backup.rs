use crate::models::AppConfig;
use serde::{Deserialize, Serialize};

pub const BACKUP_SCHEMA_VERSION: u32 = 1;
pub const BACKUP_APP_NAME: &str = "ChromaShift";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigBackup {
    pub schema_version: u32,
    pub app: String,
    #[serde(default)]
    pub exported_at: String,
    pub config: AppConfig,
}

pub fn export_backup(config: &AppConfig) -> Result<String, String> {
    let backup = ConfigBackup {
        schema_version: BACKUP_SCHEMA_VERSION,
        app: BACKUP_APP_NAME.into(),
        exported_at: chrono::Local::now().to_rfc3339(),
        config: config.clone().sanitize(),
    };
    serde_json::to_string_pretty(&backup).map_err(|err| err.to_string())
}

pub fn parse_backup(raw: &str) -> Result<AppConfig, String> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| format!("invalid JSON: {err}"))?;
    if value.get("schemaVersion").is_some() || value.get("app").is_some() {
        let backup: ConfigBackup = serde_json::from_value(value)
            .map_err(|err| format!("backup schema is invalid: {err}"))?;
        if backup.app != BACKUP_APP_NAME {
            return Err("this file is not a ChromaShift backup".into());
        }
        if backup.schema_version != BACKUP_SCHEMA_VERSION {
            return Err(format!(
                "unsupported backup schema version {}",
                backup.schema_version
            ));
        }
        return Ok(backup.config.sanitize());
    }
    let config: AppConfig =
        serde_json::from_value(value).map_err(|err| format!("config JSON is invalid: {err}"))?;
    if config.profiles.is_empty() {
        return Err("backup is missing profiles".into());
    }
    Ok(config.sanitize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppConfig, ColorAdjustments, ColorProfile};

    #[test]
    fn round_trip_backup_keeps_custom_profiles_and_schedule() {
        let mut config = AppConfig::default();
        config.profiles.push(ColorProfile::new(
            "custom-studio",
            "Studio",
            ColorAdjustments {
                gain_r: 0.92,
                temperature: 5600,
                ..ColorAdjustments::default()
            },
        ));
        config.schedule.enabled = true;
        config.schedule.night_start = "22:30".into();
        let json = export_backup(&config).unwrap();
        let loaded = parse_backup(&json).unwrap();
        assert!(loaded.profile_by_id("custom-studio").is_some());
        assert!(loaded.schedule.enabled);
        assert_eq!(loaded.schedule.night_start, "22:30");
        let studio = loaded.profile_by_id("custom-studio").unwrap();
        assert!((studio.adjustments.gain_r - 0.92).abs() < f32::EPSILON);
    }

    #[test]
    fn rejects_foreign_or_broken_backups() {
        assert!(parse_backup("not-json").is_err());
        assert!(parse_backup(r#"{"schemaVersion":1,"app":"Other","config":{}}"#).is_err());
        assert!(parse_backup(
            r#"{"schemaVersion":99,"app":"ChromaShift","exportedAt":"","config":{"profiles":[],"appRules":[],"hotkeys":[],"settings":{"autoSwitch":true,"startWithWindows":false,"restoreOnExit":true,"defaultProfileId":"default"}}}"#
        )
        .is_err());
    }

    #[test]
    fn accepts_legacy_raw_config_json() {
        let json = serde_json::to_string(&AppConfig::default()).unwrap();
        let loaded = parse_backup(&json).unwrap();
        assert_eq!(loaded.profiles.len(), 4);
    }
}
