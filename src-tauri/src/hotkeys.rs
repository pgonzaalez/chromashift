use crate::engine::Engine;
use crate::models::{HotkeyAction, HotkeyBinding};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub fn to_plugin_accelerator(accelerator: &str) -> String {
    accelerator
        .split('+')
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "ctl" => "Control".to_string(),
            "alt" | "option" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            "win" | "super" | "meta" | "cmd" | "command" => "Super".to_string(),
            other if other.len() == 1 && other.chars().next().unwrap().is_ascii_digit() => {
                format!("Digit{}", other.to_ascii_uppercase())
            }
            other if other.len() == 1 && other.chars().next().unwrap().is_ascii_alphabetic() => {
                format!("Key{}", other.to_ascii_uppercase())
            }
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

pub fn register_hotkeys(app: &AppHandle, bindings: &[HotkeyBinding]) -> Result<(), String> {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();

    for binding in bindings {
        if binding.accelerator.trim().is_empty() {
            continue;
        }
        let plugin = to_plugin_accelerator(&binding.accelerator);
        let shortcut: Shortcut = plugin
            .parse()
            .map_err(|e| format!("invalid hotkey '{}': {e}", binding.accelerator))?;
        let action = binding.action.clone();
        manager
            .on_shortcut(shortcut, move |app, _shortcut, event| {
                if event.state != ShortcutState::Pressed {
                    return;
                }
                if let Some(engine) = app.try_state::<Engine>() {
                    let result = match &action {
                        HotkeyAction::ActivateProfile { profile_id } => {
                            engine.apply_profile(profile_id)
                        }
                        HotkeyAction::ResetDefault => engine.reset_default(),
                        HotkeyAction::ToggleAutoSwitch => engine.toggle_auto_switch(),
                    };
                    if result.is_ok() {
                        engine.emit_state(app);
                        crate::tray::refresh_tray(app);
                    }
                }
            })
            .map_err(|e| format!("failed to register {}: {e}", binding.accelerator))?;
    }
    Ok(())
}

pub fn sync_from_engine(app: &AppHandle, engine: &Engine) -> Result<(), String> {
    register_hotkeys(app, &engine.config().hotkeys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_ctrl_alt_digit() {
        assert_eq!(to_plugin_accelerator("Ctrl+Alt+1"), "Control+Alt+Digit1");
        assert_eq!(to_plugin_accelerator("Ctrl+Alt+P"), "Control+Alt+KeyP");
        assert_eq!(to_plugin_accelerator("Ctrl+Alt+0"), "Control+Alt+Digit0");
    }
}
