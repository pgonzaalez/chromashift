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
    Ok(match upper.as_str() {
        "F1" => Code::F1,
        "F2" => Code::F2,
        "F3" => Code::F3,
        "F4" => Code::F4,
        "F5" => Code::F5,
        "F6" => Code::F6,
        "F7" => Code::F7,
        "F8" => Code::F8,
        "F9" => Code::F9,
        "F10" => Code::F10,
        "F11" => Code::F11,
        "F12" => Code::F12,
        "SPACE" => Code::Space,
        "TAB" => Code::Tab,
        "ENTER" | "RETURN" => Code::Enter,
        "BACKSPACE" => Code::Backspace,
        "DELETE" | "DEL" => Code::Delete,
        "INSERT" | "INS" => Code::Insert,
        "HOME" => Code::Home,
        "END" => Code::End,
        "PAGEUP" | "PRIOR" => Code::PageUp,
        "PAGEDOWN" | "NEXT" => Code::PageDown,
        "UP" | "ARROWUP" => Code::ArrowUp,
        "DOWN" | "ARROWDOWN" => Code::ArrowDown,
        "LEFT" | "ARROWLEFT" => Code::ArrowLeft,
        "RIGHT" | "ARROWRIGHT" => Code::ArrowRight,
        "MINUS" | "-" => Code::Minus,
        "EQUAL" | "=" => Code::Equal,
        "COMMA" | "," => Code::Comma,
        "PERIOD" | "." => Code::Period,
        "SLASH" | "/" => Code::Slash,
        "BACKSLASH" | "\\" => Code::Backslash,
        "SEMICOLON" | ";" => Code::Semicolon,
        "QUOTE" | "'" => Code::Quote,
        "BACKQUOTE" | "`" => Code::Backquote,
        "BRACKETLEFT" | "[" => Code::BracketLeft,
        "BRACKETRIGHT" | "]" => Code::BracketRight,
        _ => return Err(format!("unsupported hotkey key '{value}'")),
    })
}

fn is_modifier_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "ctrl"
            | "control"
            | "ctl"
            | "alt"
            | "option"
            | "shift"
            | "win"
            | "super"
            | "meta"
            | "cmd"
            | "command"
            | "platform"
    )
}

fn normalize_recorded_key(key: &str) -> Option<String> {
    let trimmed = key.trim();
    if trimmed.is_empty() || is_modifier_key(trimmed) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower == "escape" || lower == "esc" {
        return None;
    }
    if lower.len() == 1 {
        let ch = lower.chars().next().unwrap();
        if ch.is_ascii_alphanumeric() {
            return Some(ch.to_ascii_uppercase().to_string());
        }
    }
    if let Some(rest) = lower.strip_prefix('f') {
        if let Ok(index) = rest.parse::<u8>() {
            if (1..=12).contains(&index) {
                return Some(format!("F{index}"));
            }
        }
    }
    Some(match lower.as_str() {
        "space" | " " => "Space".into(),
        "tab" => "Tab".into(),
        "enter" | "return" => "Enter".into(),
        "backspace" => "Backspace".into(),
        "delete" | "del" => "Delete".into(),
        "insert" | "ins" => "Insert".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" | "prior" => "PageUp".into(),
        "pagedown" | "next" => "PageDown".into(),
        "up" | "arrowup" => "Up".into(),
        "down" | "arrowdown" => "Down".into(),
        "left" | "arrowleft" => "Left".into(),
        "right" | "arrowright" => "Right".into(),
        "-" | "minus" => "Minus".into(),
        "=" | "equal" => "Equal".into(),
        "," | "comma" => "Comma".into(),
        "." | "period" => "Period".into(),
        "/" | "slash" => "Slash".into(),
        "\\" | "backslash" => "Backslash".into(),
        ";" | "semicolon" => "Semicolon".into(),
        "'" | "quote" => "Quote".into(),
        "`" | "backquote" => "Backquote".into(),
        "[" | "bracketleft" => "BracketLeft".into(),
        "]" | "bracketright" => "BracketRight".into(),
        other => {
            let mut chars = other.chars();
            let first = chars.next()?;
            format!("{}{}", first.to_ascii_uppercase(), chars.as_str())
        }
    })
}

fn is_function_key(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10" | "F11" | "F12"
    )
}

/// Build a `HotkeyService` accelerator such as `Ctrl+Alt+1` from a recorded keystroke.
pub fn format_accelerator(
    control: bool,
    alt: bool,
    shift: bool,
    platform: bool,
    key: &str,
) -> Option<String> {
    let key = normalize_recorded_key(key)?;
    if !(control || alt || shift || platform || is_function_key(&key)) {
        return None;
    }
    let mut parts = Vec::new();
    if control {
        parts.push("Ctrl".to_string());
    }
    if alt {
        parts.push("Alt".to_string());
    }
    if shift {
        parts.push("Shift".to_string());
    }
    if platform {
        parts.push("Win".to_string());
    }
    parts.push(key);
    let accelerator = parts.join("+");
    parse_hotkey(&accelerator).ok()?;
    Some(accelerator)
}

pub fn keycap_labels(accelerator: &str) -> Vec<String> {
    accelerator
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "ctl" => "Ctrl".to_string(),
            "alt" | "option" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            "win" | "super" | "meta" | "cmd" | "command" => "Win".to_string(),
            other if other.len() == 1 => other.to_ascii_uppercase(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect()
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
            if !binding.enabled || binding.accelerator.trim().is_empty() {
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

    pub fn discard_pending(&self) {
        while GlobalHotKeyEvent::receiver().try_recv().is_ok() {}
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
                    HotkeyAction::ToggleBypass => engine.toggle_bypass(),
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
        assert!(parse_hotkey("Ctrl+Shift+F5").is_ok());
        assert!(parse_hotkey("Alt+F12").is_ok());
    }

    #[test]
    fn formats_recorded_keybinds() {
        assert_eq!(
            format_accelerator(true, true, false, false, "1").as_deref(),
            Some("Ctrl+Alt+1")
        );
        assert_eq!(
            format_accelerator(true, false, true, false, "p").as_deref(),
            Some("Ctrl+Shift+P")
        );
        assert_eq!(
            format_accelerator(false, true, false, false, "f8").as_deref(),
            Some("Alt+F8")
        );
        assert_eq!(
            format_accelerator(false, false, false, false, "F2").as_deref(),
            Some("F2")
        );
        assert_eq!(format_accelerator(false, false, false, false, "a"), None);
        assert_eq!(
            format_accelerator(true, false, false, false, "escape"),
            None
        );
        assert_eq!(format_accelerator(true, false, false, false, "shift"), None);
    }

    #[test]
    fn splits_accelerator_into_keycaps() {
        assert_eq!(
            keycap_labels("Ctrl+Alt+1"),
            vec!["Ctrl".to_string(), "Alt".to_string(), "1".to_string()]
        );
        assert_eq!(
            keycap_labels("ctrl+shift+f5"),
            vec!["Ctrl".to_string(), "Shift".to_string(), "F5".to_string()]
        );
    }
}
