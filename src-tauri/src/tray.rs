use crate::engine::Engine;
use crate::models::{ActiveColorSource, AppLanguage, ColorProfile};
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
            let copy = tray_copy(state.config.settings.language);
            let label = active_tray_label(&state, &copy);
            let auto = if state.bypass {
                copy.bypassed
            } else if state.auto_switch {
                copy.auto_on
            } else {
                copy.auto_paused
            };
            let _ = tray.set_tooltip(Some(format!("ChromaShift — {label} ({auto})")));
        }
    }
}

fn build_menu(app: &AppHandle) -> Result<Menu<tauri::Wry>, String> {
    let engine = app
        .try_state::<Engine>()
        .ok_or_else(|| "engine is not initialized".to_string())?;
    let state = engine.snapshot();
    let copy = tray_copy(state.config.settings.language);

    let mut profile_items: Vec<MenuItem<tauri::Wry>> = Vec::new();
    for profile in &state.config.profiles {
        let name = display_profile_name(profile, state.config.settings.language);
        let label = if state.active_source != ActiveColorSource::Custom
            && profile.id == state.active_profile_id
        {
            format!("● {name}")
        } else {
            name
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
    let profiles = Submenu::with_items(app, copy.switch_profile, true, &profile_refs)
        .map_err(|e| e.to_string())?;

    let auto = CheckMenuItem::with_id(
        app,
        "toggle-auto",
        copy.auto_switch,
        true,
        state.auto_switch,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let bypass = CheckMenuItem::with_id(
        app,
        "toggle-bypass",
        copy.bypass,
        true,
        state.bypass,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let reset = MenuItem::with_id(app, "reset", copy.reset, true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let reset_all = MenuItem::with_id(app, "reset-all", copy.reset_all, true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let open =
        MenuItem::with_id(app, "open", copy.open, true, None::<&str>).map_err(|e| e.to_string())?;
    let quit =
        MenuItem::with_id(app, "quit", copy.quit, true, None::<&str>).map_err(|e| e.to_string())?;
    let separator = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;

    Menu::with_items(
        app,
        &[
            &profiles, &auto, &bypass, &reset, &reset_all, &separator, &open, &quit,
        ],
    )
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
        "reset-all" => {
            let _ = engine.reset_all_displays();
            engine.emit_state(app);
            refresh_tray(app);
        }
        "toggle-auto" => {
            let _ = engine.toggle_auto_switch();
            engine.emit_state(app);
            refresh_tray(app);
        }
        "toggle-bypass" => {
            let _ = engine.toggle_bypass();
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

struct TrayCopy {
    switch_profile: &'static str,
    auto_switch: &'static str,
    bypass: &'static str,
    reset: &'static str,
    reset_all: &'static str,
    open: &'static str,
    quit: &'static str,
    auto_on: &'static str,
    auto_paused: &'static str,
    bypassed: &'static str,
    custom: &'static str,
    desktop: &'static str,
}

fn tray_copy(language: AppLanguage) -> TrayCopy {
    match language {
        AppLanguage::En => TrayCopy {
            switch_profile: "Switch profile",
            auto_switch: "Automatic per-app switching",
            bypass: "Pause / resume filter (Bypass)",
            reset: "Desktop color",
            reset_all: "Reset all displays",
            open: "Open ChromaShift",
            quit: "Quit",
            auto_on: "auto on",
            auto_paused: "auto paused",
            bypassed: "filter paused",
            custom: "Custom",
            desktop: "Desktop",
        },
        AppLanguage::Es => TrayCopy {
            switch_profile: "Cambiar perfil",
            auto_switch: "Cambio automático por app",
            bypass: "Pausar / Reanudar filtro (Bypass)",
            reset: "Color de escritorio",
            reset_all: "Restablecer pantallas a neutro",
            open: "Abrir ChromaShift",
            quit: "Salir",
            auto_on: "automático",
            auto_paused: "en pausa",
            bypassed: "filtro en pausa",
            custom: "Personalizado",
            desktop: "Escritorio",
        },
    }
}

fn display_profile_name(profile: &ColorProfile, language: AppLanguage) -> String {
    let canonical = match profile.id.as_str() {
        "default" => Some("Default"),
        "gaming" => Some("Gaming / FPS"),
        "night" => Some("Night / Reading"),
        "cinema" => Some("Cinema"),
        _ => None,
    };
    if canonical != Some(profile.name.as_str()) {
        return profile.name.clone();
    }
    match (language, profile.id.as_str()) {
        (AppLanguage::Es, "default") => "Neutro".into(),
        (AppLanguage::Es, "gaming") => "Juegos / FPS".into(),
        (AppLanguage::Es, "night") => "Noche / Lectura".into(),
        (AppLanguage::Es, "cinema") => "Cine".into(),
        _ => profile.name.clone(),
    }
}

fn active_tray_label(state: &crate::models::RuntimeState, copy: &TrayCopy) -> String {
    if state.active_source == ActiveColorSource::Custom {
        if let Some(rule_id) = &state.active_rule_id {
            if let Some(rule) = state
                .config
                .app_rules
                .iter()
                .find(|rule| &rule.id == rule_id)
            {
                if !rule.label.is_empty() {
                    return rule.label.clone();
                }
                if !rule.executable.is_empty() {
                    return rule.executable.clone();
                }
            }
        }
        return copy.custom.into();
    }
    state
        .config
        .profile_by_id(&state.active_profile_id)
        .map(|profile| display_profile_name(profile, state.config.settings.language))
        .unwrap_or_else(|| copy.desktop.into())
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
}
