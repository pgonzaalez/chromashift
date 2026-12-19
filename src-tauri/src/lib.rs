mod backup;
mod color_temp;
mod commands;
mod config;
mod displays;
mod engine;
mod hotkeys;
mod lut;
mod matching;
mod models;
mod platform;
mod safety;
mod schedule;
mod tray;
mod updater;

use engine::Engine;
use tauri::{Manager, RunEvent, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();

    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }));
    }

    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let (engine, rx) = Engine::initialize(&handle)?;
            hotkeys::sync_from_engine(&handle, &engine)?;
            app.manage(engine.clone());
            tray::setup_tray(&handle)?;

            if let Some(window) = handle.get_webview_window("main") {
                let version = handle.package_info().version.to_string();
                let _ = window.set_title(&format!("ChromaShift {version}"));
            }

            if engine.config().settings.start_with_windows {
                use tauri_plugin_autostart::ManagerExt;
                let _ = handle.autolaunch().enable();
            }

            std::thread::Builder::new()
                .name("chromashift-foreground".into())
                .spawn({
                    let handle = handle.clone();
                    move || {
                        while let Ok(foreground) = rx.recv() {
                            if let Some(engine) = handle.try_state::<Engine>() {
                                if engine.handle_foreground(foreground).is_ok() {
                                    engine.emit_state(&handle);
                                    tray::refresh_tray(&handle);
                                }
                            }
                        }
                    }
                })
                .ok();

            std::thread::Builder::new()
                .name("chromashift-schedule".into())
                .spawn({
                    let handle = handle.clone();
                    move || loop {
                        std::thread::sleep(std::time::Duration::from_secs(20));
                        if let Some(engine) = handle.try_state::<Engine>() {
                            if let Ok(Some(_)) = engine.tick_schedule() {
                                engine.emit_state(&handle);
                                tray::refresh_tray(&handle);
                            }
                        }
                    }
                })
                .ok();

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_config,
            commands::apply_profile,
            commands::preview_adjustments,
            commands::end_preview,
            commands::reset_default,
            commands::set_auto_switch,
            commands::list_processes,
            commands::get_backend_status,
            commands::curve_preview,
            commands::quit_app,
            commands::updater_configured,
            commands::app_version,
            commands::confirm_color,
            commands::revert_display,
            commands::reset_all_displays,
            commands::set_bypass,
            commands::is_extreme_color,
            commands::export_config,
            commands::import_config,
            commands::check_github_update,
            commands::open_external_url
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize = window
                    .app_handle()
                    .try_state::<Engine>()
                    .map(|engine| engine.config().settings.minimize_to_tray)
                    .unwrap_or(true);
                if minimize {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building ChromaShift")
        .run(|app, event| {
            if matches!(event, RunEvent::Exit | RunEvent::ExitRequested { .. }) {
                if let Some(engine) = app.try_state::<Engine>() {
                    engine.restore_on_exit();
                }
            }
        });
}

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
}
