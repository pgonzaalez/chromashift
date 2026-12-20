use crate::engine::Engine;
use crate::models::{HotkeyAction, HotkeyBinding};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};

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

pub fn parse_hotkey(accelerator: &str) -> Result<HotKey, String> {
    let mut mods = Modifiers::empty();
    let mut code = None;
    for part in accelerator
        .split('+')
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "ctl" => mods |= Modifiers::CONTROL,
            "alt" | "option" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            "win" | "super" | "meta" | "cmd" | "command" => mods |= Modifiers::SUPER,
            other => {
                code = Some(parse_code(other)?);
            }
        }
    }
    let code = code.ok_or_else(|| format!("invalid hotkey '{accelerator}'"))?;
    Ok(HotKey::new(Some(mods), code))
}

fn parse_code(value: &str) -> Result<Code, String> {
    let upper = value.to_ascii_uppercase();
    if upper.len() == 1 {
        let ch = upper.chars().next().unwrap();
        if ch.is_ascii_digit() {
            return Ok(match ch {
                '0' => Code::Digit0,
                '1' => Code::Digit1,
                '2' => Code::Digit2,
                '3' => Code::Digit3,
                '4' => Code::Digit4,
                '5' => Code::Digit5,
                '6' => Code::Digit6,
                '7' => Code::Digit7,
                '8' => Code::Digit8,
                '9' => Code::Digit9,
                _ => unreachable!(),
            });
        }
        if ch.is_ascii_alphabetic() {
            return Ok(match ch {
                'A' => Code::KeyA,
                'B' => Code::KeyB,
                'C' => Code::KeyC,
                'D' => Code::KeyD,
                'E' => Code::KeyE,
                'F' => Code::KeyF,
                'G' => Code::KeyG,
                'H' => Code::KeyH,
                'I' => Code::KeyI,
                'J' => Code::KeyJ,
                'K' => Code::KeyK,
                'L' => Code::KeyL,
                'M' => Code::KeyM,
                'N' => Code::KeyN,
                'O' => Code::KeyO,
                'P' => Code::KeyP,
                'Q' => Code::KeyQ,
                'R' => Code::KeyR,
                'S' => Code::KeyS,
                'T' => Code::KeyT,
                'U' => Code::KeyU,
                'V' => Code::KeyV,
                'W' => Code::KeyW,
                'X' => Code::KeyX,
                'Y' => Code::KeyY,
                'Z' => Code::KeyZ,
                _ => unreachable!(),
            });
        }
    }
    Err(format!("unsupported hotkey key '{value}'"))
}

pub struct HotkeyService {
    manager: Option<GlobalHotKeyManager>,
    registered: HashMap<u32, (HotKey, HotkeyAction)>,
}

impl HotkeyService {
    pub fn new() -> Self {
        Self {
            manager: GlobalHotKeyManager::new().ok(),
            registered: HashMap::new(),
        }
    }
}

impl Default for HotkeyService {
    fn default() -> Self {
        Self::new()
    }
}

impl HotkeyService {
    pub fn sync(&mut self, bindings: &[HotkeyBinding]) -> Result<(), String> {
        let Some(manager) = self.manager.as_ref() else {
            return Ok(());
        };
        for (hotkey, _) in self.registered.values() {
            let _ = manager.unregister(*hotkey);
        }
        self.registered.clear();
        for binding in bindings {
            if binding.accelerator.trim().is_empty() {
                continue;
            }
            let hotkey = parse_hotkey(&binding.accelerator)?;
            manager
                .register(hotkey)
                .map_err(|err| format!("failed to register {}: {err}", binding.accelerator))?;
            self.registered
                .insert(hotkey.id(), (hotkey, binding.action.clone()));
        }
        Ok(())
    }

    pub fn poll(&self, engine: &Engine) -> bool {
        let mut changed = false;
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.state != HotKeyState::Pressed {
                continue;
            }
            if let Some((_, action)) = self.registered.get(&event.id) {
                let result = match action {
                    HotkeyAction::ActivateProfile { profile_id } => {
                        engine.apply_profile(profile_id)
                    }
                    HotkeyAction::ResetDefault => engine.reset_default(),
                    HotkeyAction::ToggleAutoSwitch => engine.toggle_auto_switch(),
                };
                if result.is_ok() {
                    changed = true;
                }
            }
        }
        changed
    }
}

pub fn spawn_forwarder() -> Receiver<HotkeyAction> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("chromashift-hotkeys".into())
        .spawn(move || forward_loop(tx))
        .ok();
    rx
}

fn forward_loop(tx: Sender<HotkeyAction>) {
    let _ = tx;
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

    #[test]
    fn parses_default_accelerators() {
        assert!(parse_hotkey("Ctrl+Alt+0").is_ok());
        assert!(parse_hotkey("Ctrl+Alt+P").is_ok());
        assert!(parse_hotkey("Ctrl+Alt+1").is_ok());
    }
}
