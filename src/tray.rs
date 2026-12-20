use crate::engine::Engine;
use crate::i18n::localized_profile_name;
use crate::models::{ActiveColorSource, AppLanguage, ColorProfile, RuntimeState};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayCommand {
    Show,
    Quit,
    Reset,
    ResetAll,
    ToggleAuto,
    ToggleBypass,
    ApplyProfile(String),
}

pub struct TrayService {
    icon: Option<TrayIcon>,
}

impl TrayService {
    pub fn new(engine: &Engine) -> Self {
        #[cfg(target_os = "linux")]
        {
            let _ = gtk::init();
        }
        let icon =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build_tray(engine).ok()))
                .ok()
                .flatten();
        Self { icon }
    }

    pub fn refresh(&mut self, engine: &Engine) {
        if let Some(icon) = self.icon.as_ref() {
            if let Ok(menu) = build_menu(&engine.snapshot()) {
                icon.set_menu(Some(Box::new(menu)));
            }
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
            let _ = icon.set_tooltip(Some(format!("ChromaShift — {label} ({auto})")));
        }
    }

    pub fn poll(&self) -> Vec<TrayCommand> {
        let mut commands = Vec::new();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if let Some(command) = command_from_id(event.id.as_ref()) {
                commands.push(command);
            }
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                }
            ) {
                commands.push(TrayCommand::Show);
            }
        }
        commands
    }
}

fn command_from_id(id: &str) -> Option<TrayCommand> {
    match id {
        "open" => Some(TrayCommand::Show),
        "reset" => Some(TrayCommand::Reset),
        "reset-all" => Some(TrayCommand::ResetAll),
        "toggle-auto" => Some(TrayCommand::ToggleAuto),
        "toggle-bypass" => Some(TrayCommand::ToggleBypass),
        "quit" => Some(TrayCommand::Quit),
        other if other.starts_with("profile:") => Some(TrayCommand::ApplyProfile(
            other.trim_start_matches("profile:").to_string(),
        )),
        _ => None,
    }
}

fn build_tray(engine: &Engine) -> Result<TrayIcon, String> {
    let menu = build_menu(&engine.snapshot())?;
    TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("ChromaShift")
        .with_icon(load_icon()?)
        .build()
        .map_err(|err| err.to_string())
}

fn load_icon() -> Result<Icon, String> {
    let bytes = include_bytes!("../assets/32x32.png");
    let image = image::load_from_memory(bytes)
        .map_err(|err| err.to_string())?
        .into_rgba8();
    let (width, height) = image.dimensions();
    Icon::from_rgba(image.into_raw(), width, height).map_err(|err| err.to_string())
}

fn build_menu(state: &RuntimeState) -> Result<Menu, String> {
    let copy = tray_copy(state.config.settings.language);
    let menu = Menu::new();
    let profiles = Submenu::new(copy.switch_profile, true);
    for profile in &state.config.profiles {
        let name = display_profile_name(profile, state.config.settings.language);
        let label = if state.active_source != ActiveColorSource::Custom
            && profile.id == state.active_profile_id
        {
            format!("● {name}")
        } else {
            name
        };
        profiles
            .append(&MenuItem::with_id(
                format!("profile:{}", profile.id),
                label,
                true,
                None,
            ))
            .map_err(|err| err.to_string())?;
    }
    menu.append(&profiles).map_err(|err| err.to_string())?;
    menu.append(&CheckMenuItem::with_id(
        "toggle-auto",
        copy.auto_switch,
        true,
        state.auto_switch,
        None,
    ))
    .map_err(|err| err.to_string())?;
    menu.append(&CheckMenuItem::with_id(
        "toggle-bypass",
        copy.bypass,
        true,
        state.bypass,
        None,
    ))
    .map_err(|err| err.to_string())?;
    menu.append(&MenuItem::with_id("reset", copy.reset, true, None))
        .map_err(|err| err.to_string())?;
    menu.append(&MenuItem::with_id("reset-all", copy.reset_all, true, None))
        .map_err(|err| err.to_string())?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(|err| err.to_string())?;
    menu.append(&MenuItem::with_id("open", copy.open, true, None))
        .map_err(|err| err.to_string())?;
    menu.append(&MenuItem::with_id("quit", copy.quit, true, None))
        .map_err(|err| err.to_string())?;
    Ok(menu)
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
    localized_profile_name(&profile.id, &profile.name, language)
}

fn active_tray_label(state: &RuntimeState, copy: &TrayCopy) -> String {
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
