use crate::engine::Engine;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub fn setup_tray(app: &AppHandle) -> Result<(), String> {
    let menu = build_menu(app)?;
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| "missing default window icon".to_string())?;

    TrayIconBuilder::with_id("chromashift-tray")
        .icon(icon)
        .tooltip("ChromaShift")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| handle_menu(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn refresh_tray(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id("chromashift-tray") {
        if let Ok(menu) = build_menu(app) {
            let _ = tray.set_menu(Some(menu));
        }
        if let Some(engine) = app.try_state::<Engine>() {
            let state = engine.snapshot();
            let profile = state
                .config
                .profile_by_id(&state.active_profile_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Default".into());
            let auto = if state.auto_switch {
                "auto on"
            } else {
                "auto paused"
            };
            let _ = tray.set_tooltip(Some(format!("ChromaShift — {profile} ({auto})")));
        }
    }
}

fn build_menu(app: &AppHandle) -> Result<Menu<tauri::Wry>, String> {
    let engine = app
        .try_state::<Engine>()
        .ok_or_else(|| "engine is not initialized".to_string())?;
    let state = engine.snapshot();

    let mut profile_items: Vec<MenuItem<tauri::Wry>> = Vec::new();
    for profile in &state.config.profiles {
        let label = if profile.id == state.active_profile_id {
            format!("● {}", profile.name)
        } else {
            profile.name.clone()
        };
        profile_items.push(
            MenuItem::with_id(
                app,
                format!("profile:{}", profile.id),
                label,
                true,
                None::<&str>,
            )
            .map_err(|e| e.to_string())?,
        );
    }
    let profile_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = profile_items
        .iter()
        .map(|item| item as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
        .collect();
    let profiles = Submenu::with_items(app, "Switch profile", true, &profile_refs)
        .map_err(|e| e.to_string())?;

    let auto = CheckMenuItem::with_id(
        app,
        "toggle-auto",
        "Automatic per-app switching",
        true,
        state.auto_switch,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let reset = MenuItem::with_id(app, "reset", "Reset to Default", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let open = MenuItem::with_id(app, "open", "Open ChromaShift", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let quit =
        MenuItem::with_id(app, "quit", "Quit", true, None::<&str>).map_err(|e| e.to_string())?;
    let separator = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;

    Menu::with_items(app, &[&profiles, &auto, &reset, &separator, &open, &quit])
        .map_err(|e| e.to_string())
}

fn handle_menu(app: &AppHandle, id: &str) {
    let Some(engine) = app.try_state::<Engine>() else {
        return;
    };
    match id {
        "open" => show_main_window(app),
        "reset" => {
            let _ = engine.reset_default();
            engine.emit_state(app);
            refresh_tray(app);
        }
        "toggle-auto" => {
            let _ = engine.toggle_auto_switch();
            engine.emit_state(app);
            refresh_tray(app);
        }
        "quit" => {
            engine.restore_on_exit();
            app.exit(0);
        }
        other if other.starts_with("profile:") => {
            let profile_id = other.trim_start_matches("profile:");
            let _ = engine.apply_profile(profile_id);
            engine.emit_state(app);
            refresh_tray(app);
        }
        _ => {}
    }
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
}
