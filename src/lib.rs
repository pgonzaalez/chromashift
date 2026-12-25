pub mod autostart;
pub mod backup;
pub mod color_temp;
pub mod config;
pub mod crashlog;
pub mod displays;
pub mod engine;
pub mod hotkeys;
#[cfg(windows)]
mod hotkeys_win;
pub mod i18n;
pub mod instance;
pub mod lut;
pub mod mag_effect;
pub mod matching;
pub mod models;
pub mod paths;
pub mod platform;
pub mod profiles;
pub mod safety;
pub mod schedule;
pub mod session;
pub mod shell_cache;
pub mod tray;
pub mod updater;

pub use engine::Engine;
pub use paths::APP_VERSION;

#[cfg(test)]
mod integration_tests {
    use crate::config::{load_from_path, save_to_path};
    use crate::lut::build_gamma_ramp;
    use crate::matching::match_profile_id;
    use crate::models::AppConfig;

    #[test]
    fn default_config_round_trip_and_matching() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("chromashift.json");
        let mut config = AppConfig::default();
        config.app_rules.push(crate::models::AppRule {
            id: "r1".into(),
            executable: "VALORANT-Win64-Shipping.exe".into(),
            profile_id: "gaming".into(),
            ..crate::models::AppRule::default()
        });
        save_to_path(&path, &config).unwrap();
        let mut loaded = load_from_path(&path).unwrap();
        assert_eq!(
            match_profile_id(
                r"C:\Riot Games\VALORANT\live\VALORANT-Win64-Shipping.exe",
                &loaded.app_rules,
                &loaded.settings.default_profile_id
            ),
            "gaming"
        );
        let ramp = build_gamma_ramp(&loaded.default_profile().adjustments);
        assert_eq!(ramp[0].len(), 256);
        assert!(loaded.settings.minimize_to_tray);
        assert_eq!(loaded.settings.language, crate::models::AppLanguage::Es);

        let mut custom = crate::models::AppRule {
            id: "solo".into(),
            executable: "notepad.exe".into(),
            color_mode: crate::models::AppColorMode::Custom,
            adjustments: crate::models::ColorAdjustments {
                vibrance: 40.0,
                ..crate::models::ColorAdjustments::default()
            },
            ..crate::models::AppRule::default()
        };
        loaded.app_rules.push(custom.clone());
        assert!(matches!(
            crate::matching::resolve_foreground("notepad.exe", &loaded.app_rules, "default"),
            crate::matching::ResolvedColor::RuleCustom {
                rule_id: "solo",
                ..
            }
        ));
        custom.enabled = false;
        loaded.app_rules.pop();
        loaded.app_rules.push(custom);
        assert!(matches!(
            crate::matching::resolve_foreground("notepad.exe", &loaded.app_rules, "default"),
            crate::matching::ResolvedColor::Desktop("default")
        ));
    }

    #[test]
    fn engine_initializes_against_stub_displays() {
        let _guard = crate::engine::lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) = crate::Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        let state = engine.snapshot();
        assert!(!state.backend.displays.is_empty());
        assert_eq!(
            state.config.settings.language,
            crate::models::AppLanguage::Es
        );
        let applied = engine
            .confirm_color(
                crate::models::ColorAdjustments {
                    brightness: 0.9,
                    temperature: 5000,
                    ..crate::models::ColorAdjustments::default()
                },
                state.backend.displays[0].id.clone(),
            )
            .unwrap();
        assert!((applied.applied_adjustments.brightness - 0.9).abs() < f32::EPSILON);
        engine.reset_all_displays().unwrap();
        let reset = engine.snapshot();
        assert!((reset.applied_adjustments.brightness - 1.0).abs() < f32::EPSILON);
    }
}
