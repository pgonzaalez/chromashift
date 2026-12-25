use crate::engine::Engine;
use crate::models::{HotkeyAction, HotkeyBinding};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
#[cfg(not(windows))]
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
#[cfg(not(windows))]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HotkeyModifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub platform: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyCaptureEvent {
    Key {
        modifiers: HotkeyModifiers,
        key: String,
    },
    Cancel,
}

pub const MOUSE_LEFT: &str = "MouseLeft";
pub const MOUSE_RIGHT: &str = "MouseRight";
pub const MOUSE_MIDDLE: &str = "MouseMiddle";
pub const MOUSE_BACK: &str = "MouseBack";
pub const MOUSE_FORWARD: &str = "MouseForward";

pub fn mouse_button_code(name: &str) -> Option<u32> {
    Some(match name {
        MOUSE_LEFT => 1,
        MOUSE_RIGHT => 2,
        MOUSE_MIDDLE => 3,
        MOUSE_BACK => 4,
        MOUSE_FORWARD => 5,
        _ => return None,
    })
}

pub fn mouse_button_name(code: u32) -> Option<&'static str> {
    Some(match code {
        1 => MOUSE_LEFT,
        2 => MOUSE_RIGHT,
        3 => MOUSE_MIDDLE,
        4 => MOUSE_BACK,
        5 => MOUSE_FORWARD,
        _ => return None,
    })
}

fn is_modifier_word(word: &str) -> bool {
    matches!(
        word,
        "ctrl"
            | "control"
            | "ctl"
            | "ctrlleft"
            | "ctrlright"
            | "alt"
            | "option"
            | "altleft"
            | "altright"
            | "shift"
            | "shiftleft"
            | "shiftright"
            | "win"
            | "windows"
            | "super"
            | "meta"
            | "cmd"
            | "command"
            | "platform"
            | "fn"
            | "function"
            | "os"
    )
}

/// Map a key name coming from GPUI, config, or the Windows hook onto the
/// canonical spelling stored in `HotkeyBinding.accelerator`.
pub fn canonical_key_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if is_modifier_word(&lower) {
        return None;
    }
    if lower.chars().count() == 1 {
        let ch = lower.chars().next().unwrap();
        return Some(match ch {
            'a'..='z' => ch.to_ascii_uppercase().to_string(),
            '0'..='9' => ch.to_string(),
            '-' => "Minus".into(),
            '=' => "Equal".into(),
            ',' => "Comma".into(),
            '.' => "Period".into(),
            '/' => "Slash".into(),
            '\\' => "Backslash".into(),
            ';' => "Semicolon".into(),
            '\'' => "Quote".into(),
            '`' => "Backquote".into(),
            '[' => "BracketLeft".into(),
            ']' => "BracketRight".into(),
            _ => ch.to_uppercase().to_string(),
        });
    }
    if let Some(rest) = lower.strip_prefix('f') {
        if let Ok(index) = rest.parse::<u8>() {
            if (1..=24).contains(&index) {
                return Some(format!("F{index}"));
            }
        }
    }
    if let Some(rest) = lower
        .strip_prefix("numpad")
        .or_else(|| lower.strip_prefix("num"))
    {
        if let Ok(index) = rest.parse::<u8>() {
            if index <= 9 && rest.len() == 1 {
                return Some(format!("Numpad{index}"));
            }
        }
    }
    if let Some(hex) = lower
        .strip_prefix("vk_")
        .or_else(|| lower.strip_prefix("vk"))
    {
        if hex.len() <= 2 && !hex.is_empty() {
            if let Ok(code) = u32::from_str_radix(hex, 16) {
                if code > 0 && code <= 0xFF {
                    return Some(format!("VK_{code:02X}"));
                }
            }
        }
    }
    let canonical = match lower.as_str() {
        "space" | " " => "Space",
        "tab" => "Tab",
        "enter" | "return" => "Enter",
        "backspace" => "Backspace",
        "delete" | "del" => "Delete",
        "insert" | "ins" => "Insert",
        "home" => "Home",
        "end" => "End",
        "pageup" | "prior" | "pgup" => "PageUp",
        "pagedown" | "next" | "pgdn" => "PageDown",
        "up" | "arrowup" => "Up",
        "down" | "arrowdown" => "Down",
        "left" | "arrowleft" => "Left",
        "right" | "arrowright" => "Right",
        "escape" | "esc" => "Escape",
        "menu" | "contextmenu" | "context" | "apps" => "Menu",
        "capslock" | "caps" => "CapsLock",
        "numlock" | "num" => "NumLock",
        "scrolllock" | "scroll" => "ScrollLock",
        "pause" | "break" => "Pause",
        "printscreen" | "prtsc" | "print" | "sysrq" => "PrintScreen",
        "minus" => "Minus",
        "equal" => "Equal",
        "comma" => "Comma",
        "period" => "Period",
        "slash" => "Slash",
        "backslash" => "Backslash",
        "semicolon" => "Semicolon",
        "quote" | "apostrophe" => "Quote",
        "backquote" | "grave" | "backtick" => "Backquote",
        "bracketleft" => "BracketLeft",
        "bracketright" => "BracketRight",
        "intlbackslash" | "oem102" | "intlro" => "IntlBackslash",
        "numpadadd" | "numpadplus" | "numadd" | "numplus" => "NumpadAdd",
        "numpadsubtract" | "numpadminus" | "numminus" => "NumpadSubtract",
        "numpadmultiply" | "numpadstar" | "numstar" => "NumpadMultiply",
        "numpaddivide" | "numpadslash" | "numslash" => "NumpadDivide",
        "numpaddecimal" | "numpaddot" | "numdot" => "NumpadDecimal",
        "numpadenter" | "numenter" => "NumpadEnter",
        "numpadequal" => "NumpadEqual",
        "numpadcomma" | "numcomma" => "NumpadComma",
        "numpadclear" => "NumpadClear",
        "mediaplaypause" | "playpause" => "MediaPlayPause",
        "mediastop" => "MediaStop",
        "mediatracknext" | "medianext" | "medianexttrack" => "MediaTrackNext",
        "mediatrackprevious" | "mediaprevious" | "mediaprevtrack" => "MediaTrackPrevious",
        "mediaplay" | "play" => "MediaPlay",
        "mediapause" => "MediaPause",
        "mediarecord" => "MediaRecord",
        "mediarewind" => "MediaRewind",
        "mediafastforward" => "MediaFastForward",
        "mediaselect" => "MediaSelect",
        "volumeup" | "audiovolumeup" | "volup" => "VolumeUp",
        "volumedown" | "audiovolumedown" | "voldown" => "VolumeDown",
        "volumemute" | "audiovolumemute" | "mute" => "VolumeMute",
        "browserback" | "back" => "BrowserBack",
        "browserforward" | "forward" => "BrowserForward",
        "browserrefresh" | "refresh" => "BrowserRefresh",
        "browsersearch" | "search" => "BrowserSearch",
        "browserfavorites" | "favorites" => "BrowserFavorites",
        "browserhome" => "BrowserHome",
        "browserstop" => "BrowserStop",
        "launchmail" | "mail" => "LaunchMail",
        "launchapp1" => "LaunchApp1",
        "launchapp2" => "LaunchApp2",
        "launchassistant" => "LaunchAssistant",
        "launchcontrolpanel" => "LaunchControlPanel",
        "launchscreensaver" => "LaunchScreenSaver",
        "sleep" => "Sleep",
        "wakeup" => "WakeUp",
        "power" => "Power",
        "eject" => "Eject",
        "brightnessup" => "BrightnessUp",
        "brightnessdown" => "BrightnessDown",
        "displaytoggleintext" => "DisplayToggleIntExt",
        "mouseleft" | "mouse1" | "lmb" | "leftclick" | "leftbutton" => MOUSE_LEFT,
        "mouseright" | "mouse2" | "rmb" | "rightclick" | "rightbutton" => MOUSE_RIGHT,
        "mousemiddle" | "mouse3" | "mmb" | "middleclick" | "middlebutton" => MOUSE_MIDDLE,
        "mouseback" | "mouse4" | "mousex1" | "xbutton1" | "x1" | "mousebackward" => MOUSE_BACK,
        "mouseforward" | "mouse5" | "mousex2" | "xbutton2" | "x2" | "mousefwd" => MOUSE_FORWARD,
        _ => return None,
    };
    Some(canonical.to_string())
}

/// Parse an accelerator into modifiers plus its canonical key or mouse button.
pub fn parse_accelerator(accelerator: &str) -> Option<(HotkeyModifiers, String)> {
    let mut mods = HotkeyModifiers::default();
    let mut key = None;
    for part in accelerator
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "ctl" => mods.control = true,
            "alt" | "option" => mods.alt = true,
            "shift" => mods.shift = true,
            "win" | "windows" | "super" | "meta" | "cmd" | "command" | "platform" => {
                mods.platform = true
            }
            _ => {
                let canonical = canonical_key_name(part)?;
                if key.is_some() {
                    return None;
                }
                key = Some(canonical);
            }
        }
    }
    key.map(|key| (mods, key))
}

pub fn parse_hotkey(accelerator: &str) -> Result<HotKey, String> {
    let (flags, key) =
        parse_accelerator(accelerator).ok_or_else(|| format!("invalid hotkey '{accelerator}'"))?;
    let mut mods = Modifiers::empty();
    if flags.control {
        mods |= Modifiers::CONTROL;
    }
    if flags.alt {
        mods |= Modifiers::ALT;
    }
    if flags.shift {
        mods |= Modifiers::SHIFT;
    }
    if flags.platform {
        mods |= Modifiers::META;
    }
    let code = parse_code(&key)?;
    Ok(HotKey::new(Some(mods), code))
}

fn parse_code(value: &str) -> Result<Code, String> {
    let upper = value.to_ascii_uppercase();
    if upper.chars().count() == 1 {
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
        "F13" => Code::F13,
        "F14" => Code::F14,
        "F15" => Code::F15,
        "F16" => Code::F16,
        "F17" => Code::F17,
        "F18" => Code::F18,
        "F19" => Code::F19,
        "F20" => Code::F20,
        "F21" => Code::F21,
        "F22" => Code::F22,
        "F23" => Code::F23,
        "F24" => Code::F24,
        "SPACE" => Code::Space,
        "TAB" => Code::Tab,
        "ENTER" => Code::Enter,
        "BACKSPACE" => Code::Backspace,
        "DELETE" => Code::Delete,
        "INSERT" => Code::Insert,
        "HOME" => Code::Home,
        "END" => Code::End,
        "PAGEUP" => Code::PageUp,
        "PAGEDOWN" => Code::PageDown,
        "UP" => Code::ArrowUp,
        "DOWN" => Code::ArrowDown,
        "LEFT" => Code::ArrowLeft,
        "RIGHT" => Code::ArrowRight,
        "ESCAPE" => Code::Escape,
        "MENU" => Code::ContextMenu,
        "CAPSLOCK" => Code::CapsLock,
        "NUMLOCK" => Code::NumLock,
        "SCROLLLOCK" => Code::ScrollLock,
        "PAUSE" => Code::Pause,
        "PRINTSCREEN" => Code::PrintScreen,
        "MINUS" => Code::Minus,
        "EQUAL" => Code::Equal,
        "COMMA" => Code::Comma,
        "PERIOD" => Code::Period,
        "SLASH" => Code::Slash,
        "BACKSLASH" => Code::Backslash,
        "SEMICOLON" => Code::Semicolon,
        "QUOTE" => Code::Quote,
        "BACKQUOTE" => Code::Backquote,
        "BRACKETLEFT" => Code::BracketLeft,
        "BRACKETRIGHT" => Code::BracketRight,
        "INTLBACKSLASH" => Code::IntlBackslash,
        "NUMPAD0" => Code::Numpad0,
        "NUMPAD1" => Code::Numpad1,
        "NUMPAD2" => Code::Numpad2,
        "NUMPAD3" => Code::Numpad3,
        "NUMPAD4" => Code::Numpad4,
        "NUMPAD5" => Code::Numpad5,
        "NUMPAD6" => Code::Numpad6,
        "NUMPAD7" => Code::Numpad7,
        "NUMPAD8" => Code::Numpad8,
        "NUMPAD9" => Code::Numpad9,
        "NUMPADADD" => Code::NumpadAdd,
        "NUMPADSUBTRACT" => Code::NumpadSubtract,
        "NUMPADMULTIPLY" => Code::NumpadMultiply,
        "NUMPADDIVIDE" => Code::NumpadDivide,
        "NUMPADDECIMAL" => Code::NumpadDecimal,
        "NUMPADENTER" => Code::NumpadEnter,
        "NUMPADEQUAL" => Code::NumpadEqual,
        "NUMPADCOMMA" => Code::NumpadComma,
        "NUMPADCLEAR" => Code::NumpadClear,
        "MEDIAPLAYPAUSE" => Code::MediaPlayPause,
        "MEDIASTOP" => Code::MediaStop,
        "MEDIATRACKNEXT" => Code::MediaTrackNext,
        "MEDIATRACKPREVIOUS" => Code::MediaTrackPrevious,
        "MEDIAPLAY" => Code::MediaPlay,
        "MEDIAPAUSE" => Code::MediaPause,
        "MEDIARECORD" => Code::MediaRecord,
        "MEDIAREWIND" => Code::MediaRewind,
        "MEDIAFASTFORWARD" => Code::MediaFastForward,
        "MEDIASELECT" => Code::MediaSelect,
        "VOLUMEUP" => Code::AudioVolumeUp,
        "VOLUMEDOWN" => Code::AudioVolumeDown,
        "VOLUMEMUTE" => Code::AudioVolumeMute,
        "BROWSERBACK" => Code::BrowserBack,
        "BROWSERFORWARD" => Code::BrowserForward,
        "BROWSERREFRESH" => Code::BrowserRefresh,
        "BROWSERSEARCH" => Code::BrowserSearch,
        "BROWSERFAVORITES" => Code::BrowserFavorites,
        "BROWSERHOME" => Code::BrowserHome,
        "BROWSERSTOP" => Code::BrowserStop,
        "LAUNCHMAIL" => Code::LaunchMail,
        "LAUNCHAPP1" => Code::LaunchApp1,
        "LAUNCHAPP2" => Code::LaunchApp2,
        "LAUNCHASSISTANT" => Code::LaunchAssistant,
        "LAUNCHCONTROLPANEL" => Code::LaunchControlPanel,
        "LAUNCHSCREENSAVER" => Code::LaunchScreenSaver,
        "SLEEP" => Code::Sleep,
        "WAKEUP" => Code::WakeUp,
        "POWER" => Code::Power,
        "EJECT" => Code::Eject,
        "BRIGHTNESSUP" => Code::BrightnessUp,
        "BRIGHTNESSDOWN" => Code::BrightnessDown,
        "DISPLAYTOGGLEINTEXT" => Code::DisplayToggleIntExt,
        _ => return Err(format!("unsupported hotkey key '{value}'")),
    })
}

/// Windows virtual-key code for a canonical key name. Unknown keys captured
/// as `VK_XX` round-trip through the hex fallback.
pub fn key_name_to_vk(name: &str) -> Option<u32> {
    let canonical = canonical_key_name(name)?;
    if let Some(hex) = canonical.strip_prefix("VK_") {
        return u32::from_str_radix(hex, 16).ok();
    }
    if canonical.chars().count() == 1 {
        let ch = canonical.chars().next()?.to_ascii_uppercase();
        if ch.is_ascii_alphanumeric() {
            return Some(ch as u32);
        }
    }
    Some(match canonical.as_str() {
        "Backspace" => 0x08,
        "Tab" => 0x09,
        "NumpadClear" => 0x0C,
        "Enter" | "NumpadEnter" => 0x0D,
        "Pause" => 0x13,
        "CapsLock" => 0x14,
        "Escape" => 0x1B,
        "Space" => 0x20,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "Left" => 0x25,
        "Up" => 0x26,
        "Right" => 0x27,
        "Down" => 0x28,
        "PrintScreen" => 0x2C,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        "Menu" => 0x5D,
        "Sleep" => 0x5F,
        "Numpad0" => 0x60,
        "Numpad1" => 0x61,
        "Numpad2" => 0x62,
        "Numpad3" => 0x63,
        "Numpad4" => 0x64,
        "Numpad5" => 0x65,
        "Numpad6" => 0x66,
        "Numpad7" => 0x67,
        "Numpad8" => 0x68,
        "Numpad9" => 0x69,
        "NumpadMultiply" => 0x6A,
        "NumpadAdd" => 0x6B,
        "NumpadComma" => 0x6C,
        "NumpadSubtract" => 0x6D,
        "NumpadDecimal" => 0x6E,
        "NumpadDivide" => 0x6F,
        "F1" => 0x70,
        "F2" => 0x71,
        "F3" => 0x72,
        "F4" => 0x73,
        "F5" => 0x74,
        "F6" => 0x75,
        "F7" => 0x76,
        "F8" => 0x77,
        "F9" => 0x78,
        "F10" => 0x79,
        "F11" => 0x7A,
        "F12" => 0x7B,
        "F13" => 0x7C,
        "F14" => 0x7D,
        "F15" => 0x7E,
        "F16" => 0x7F,
        "F17" => 0x80,
        "F18" => 0x81,
        "F19" => 0x82,
        "F20" => 0x83,
        "F21" => 0x84,
        "F22" => 0x85,
        "F23" => 0x86,
        "F24" => 0x87,
        "NumLock" => 0x90,
        "ScrollLock" => 0x91,
        "BrowserBack" => 0xA6,
        "BrowserForward" => 0xA7,
        "BrowserRefresh" => 0xA8,
        "BrowserStop" => 0xA9,
        "BrowserSearch" => 0xAA,
        "BrowserFavorites" => 0xAB,
        "BrowserHome" => 0xAC,
        "VolumeMute" => 0xAD,
        "VolumeDown" => 0xAE,
        "VolumeUp" => 0xAF,
        "MediaTrackNext" => 0xB0,
        "MediaTrackPrevious" => 0xB1,
        "MediaStop" => 0xB2,
        "MediaPlayPause" => 0xB3,
        "LaunchMail" => 0xB4,
        "MediaSelect" => 0xB5,
        "LaunchApp1" => 0xB6,
        "LaunchApp2" => 0xB7,
        "Semicolon" => 0xBA,
        "Equal" => 0xBB,
        "Comma" => 0xBC,
        "Minus" => 0xBD,
        "Period" => 0xBE,
        "Slash" => 0xBF,
        "Backquote" => 0xC0,
        "BracketLeft" => 0xDB,
        "Backslash" => 0xDC,
        "BracketRight" => 0xDD,
        "Quote" => 0xDE,
        "IntlBackslash" => 0xE2,
        _ => return None,
    })
}

/// Canonical key name for a Windows virtual-key code. Codes without a friendly
/// name stay bindable as `VK_XX`.
pub fn vk_to_key_name(vk: u32) -> String {
    let name = match vk {
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0C => "NumpadClear",
        0x0D => "Enter",
        0x13 => "Pause",
        0x14 => "CapsLock",
        0x1B => "Escape",
        0x20 => "Space",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x2C => "PrintScreen",
        0x2D => "Insert",
        0x2E => "Delete",
        0x30..=0x39 => {
            return ((vk as u8) as char).to_string();
        }
        0x41..=0x5A => {
            return ((vk as u8) as char).to_string();
        }
        0x5D => "Menu",
        0x5F => "Sleep",
        0x60..=0x69 => return format!("Numpad{}", vk - 0x60),
        0x6A => "NumpadMultiply",
        0x6B => "NumpadAdd",
        0x6C => "NumpadComma",
        0x6D => "NumpadSubtract",
        0x6E => "NumpadDecimal",
        0x6F => "NumpadDivide",
        0x70..=0x87 => return format!("F{}", vk - 0x6F),
        0x90 => "NumLock",
        0x91 => "ScrollLock",
        0xA6 => "BrowserBack",
        0xA7 => "BrowserForward",
        0xA8 => "BrowserRefresh",
        0xA9 => "BrowserStop",
        0xAA => "BrowserSearch",
        0xAB => "BrowserFavorites",
        0xAC => "BrowserHome",
        0xAD => "VolumeMute",
        0xAE => "VolumeDown",
        0xAF => "VolumeUp",
        0xB0 => "MediaTrackNext",
        0xB1 => "MediaTrackPrevious",
        0xB2 => "MediaStop",
        0xB3 => "MediaPlayPause",
        0xB4 => "LaunchMail",
        0xB5 => "MediaSelect",
        0xB6 => "LaunchApp1",
        0xB7 => "LaunchApp2",
        0xBA => "Semicolon",
        0xBB => "Equal",
        0xBC => "Comma",
        0xBD => "Minus",
        0xBE => "Period",
        0xBF => "Slash",
        0xC0 => "Backquote",
        0xDB => "BracketLeft",
        0xDC => "Backslash",
        0xDD => "BracketRight",
        0xDE => "Quote",
        0xE2 => "IntlBackslash",
        _ => return format!("VK_{vk:02X}"),
    };
    name.to_string()
}

/// Build a `HotkeyService` accelerator from a recorded keystroke. Any key,
/// including mouse buttons, can be bound with or without modifiers.
pub fn format_accelerator(
    control: bool,
    alt: bool,
    shift: bool,
    platform: bool,
    key: &str,
) -> Option<String> {
    let key = canonical_key_name(key)?;
    if key == "Escape" {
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
    parse_accelerator(&accelerator)?;
    Some(accelerator)
}

fn keycap_label(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "ctrl" | "control" | "ctl" => return "Ctrl".into(),
        "alt" | "option" => return "Alt".into(),
        "shift" => return "Shift".into(),
        "win" | "windows" | "super" | "meta" | "cmd" | "command" | "platform" => {
            return "Win".into()
        }
        _ => {}
    }
    let Some(canonical) = canonical_key_name(raw) else {
        let mut chars = raw.chars();
        return match chars.next() {
            Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
            None => String::new(),
        };
    };
    let label = match canonical.as_str() {
        "MouseLeft" => "LMB",
        "MouseRight" => "RMB",
        "MouseMiddle" => "MMB",
        "MouseBack" => "Mouse 4",
        "MouseForward" => "Mouse 5",
        "PageUp" => "Page Up",
        "PageDown" => "Page Down",
        "CapsLock" => "Caps Lock",
        "NumLock" => "Num Lock",
        "ScrollLock" => "Scroll Lock",
        "PrintScreen" => "Print Screen",
        "Backspace" => "Backspace",
        "Escape" => "Esc",
        "Menu" => "Menu",
        "Numpad0" => "Num 0",
        "Numpad1" => "Num 1",
        "Numpad2" => "Num 2",
        "Numpad3" => "Num 3",
        "Numpad4" => "Num 4",
        "Numpad5" => "Num 5",
        "Numpad6" => "Num 6",
        "Numpad7" => "Num 7",
        "Numpad8" => "Num 8",
        "Numpad9" => "Num 9",
        "NumpadAdd" => "Num +",
        "NumpadSubtract" => "Num -",
        "NumpadMultiply" => "Num *",
        "NumpadDivide" => "Num /",
        "NumpadDecimal" => "Num .",
        "NumpadEnter" => "Num Enter",
        "NumpadEqual" => "Num =",
        "NumpadComma" => "Num ,",
        "NumpadClear" => "Num Clear",
        "MediaPlayPause" => "Play/Pause",
        "MediaStop" => "Media Stop",
        "MediaTrackNext" => "Next Track",
        "MediaTrackPrevious" => "Prev Track",
        "VolumeUp" => "Vol Up",
        "VolumeDown" => "Vol Down",
        "VolumeMute" => "Mute",
        "BrowserBack" => "Back",
        "BrowserForward" => "Forward",
        "BrowserRefresh" => "Refresh",
        "BrowserSearch" => "Search",
        "BrowserFavorites" => "Favorites",
        "BrowserHome" => "Browser Home",
        "BrowserStop" => "Browser Stop",
        "LaunchMail" => "Mail",
        "Sleep" => "Sleep",
        "WakeUp" => "Wake Up",
        "BrightnessUp" => "Bright +",
        "BrightnessDown" => "Bright -",
        other if other.starts_with("VK_") => return format!("VK {}", &other[3..]),
        other => other,
    };
    if label.chars().count() == 1 {
        return label.to_ascii_uppercase();
    }
    label.to_string()
}

pub fn keycap_labels(accelerator: &str) -> Vec<String> {
    accelerator
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(keycap_label)
        .collect()
}

pub struct HotkeyService {
    #[cfg(windows)]
    hook: crate::hotkeys_win::InputHook,
    #[cfg(not(windows))]
    manager: Option<GlobalHotKeyManager>,
    #[cfg(not(windows))]
    registered: HashMap<u32, (HotKey, HotkeyAction)>,
}

impl HotkeyService {
    pub fn new() -> Self {
        #[cfg(windows)]
        {
            Self {
                hook: crate::hotkeys_win::InputHook::new(),
            }
        }
        #[cfg(not(windows))]
        {
            Self {
                manager: GlobalHotKeyManager::new().ok(),
                registered: HashMap::new(),
            }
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
        #[cfg(windows)]
        {
            self.hook.set_bindings(bindings)
        }
        #[cfg(not(windows))]
        {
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
    }

    /// While recording a binding, the Windows hook captures the next key or
    /// mouse button globally. No-op on other platforms.
    pub fn begin_capture(&mut self) {
        #[cfg(windows)]
        self.hook.begin_capture();
    }

    pub fn end_capture(&mut self) {
        #[cfg(windows)]
        self.hook.end_capture();
    }

    pub fn take_capture(&self) -> Option<HotkeyCaptureEvent> {
        #[cfg(windows)]
        {
            self.hook.take_capture()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn discard_pending(&self) {
        #[cfg(windows)]
        self.hook.discard_pending();
        #[cfg(not(windows))]
        while GlobalHotKeyEvent::receiver().try_recv().is_ok() {}
    }

    pub fn poll(&self, engine: &Engine) -> bool {
        #[cfg(windows)]
        {
            let mut changed = false;
            while let Some(action) = self.hook.try_recv_action() {
                if apply_action(engine, &action) {
                    changed = true;
                }
            }
            changed
        }
        #[cfg(not(windows))]
        {
            let mut changed = false;
            while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
                if event.state != HotKeyState::Pressed {
                    continue;
                }
                if let Some((_, action)) = self.registered.get(&event.id) {
                    if apply_action(engine, action) {
                        changed = true;
                    }
                }
            }
            changed
        }
    }
}

fn apply_action(engine: &Engine, action: &HotkeyAction) -> bool {
    let result = match action {
        HotkeyAction::ActivateProfile { profile_id } => engine.apply_profile(profile_id),
        HotkeyAction::ResetDefault => engine.reset_default(),
        HotkeyAction::ToggleAutoSwitch => engine.toggle_auto_switch(),
        HotkeyAction::ToggleBypass => engine.toggle_bypass(),
    };
    result.is_ok()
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
    fn accepts_any_key_without_modifiers() {
        assert!(parse_hotkey("A").is_ok());
        assert!(parse_hotkey("F13").is_ok());
        assert!(parse_hotkey("PrintScreen").is_ok());
        assert!(parse_hotkey("MediaPlayPause").is_ok());
        assert!(parse_hotkey("NumpadAdd").is_ok());
        assert!(parse_hotkey("Ctrl+PrintScreen").is_ok());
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
        assert_eq!(
            format_accelerator(false, false, false, false, "a").as_deref(),
            Some("A")
        );
        assert_eq!(
            format_accelerator(false, false, false, false, "printscreen").as_deref(),
            Some("PrintScreen")
        );
        assert_eq!(
            format_accelerator(false, false, false, false, "MouseBack").as_deref(),
            Some("MouseBack")
        );
        assert_eq!(
            format_accelerator(true, false, false, false, "mouse4").as_deref(),
            Some("Ctrl+MouseBack")
        );
        assert_eq!(
            format_accelerator(true, false, false, false, "escape"),
            None
        );
        assert_eq!(format_accelerator(true, false, false, false, "shift"), None);
    }

    #[test]
    fn parses_mouse_and_unknown_keys() {
        let (mods, key) = parse_accelerator("Ctrl+MouseBack").unwrap();
        assert!(mods.control);
        assert_eq!(key, MOUSE_BACK);
        assert_eq!(mouse_button_code(&key), Some(4));

        let (_, key) = parse_accelerator("VK_DF").unwrap();
        assert_eq!(key, "VK_DF");
        assert_eq!(key_name_to_vk(&key), Some(0xDF));
        assert_eq!(vk_to_key_name(0xDF), "VK_DF");
    }

    #[test]
    fn vk_and_canonical_names_round_trip() {
        for vk in [0x41u32, 0x31, 0x70, 0x87, 0xBA, 0xE2, 0xB3, 0xAF] {
            let name = vk_to_key_name(vk);
            assert_eq!(key_name_to_vk(&name), Some(vk), "vk {vk:#x} -> {name}");
        }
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
        assert_eq!(keycap_labels("PrintScreen"), vec!["Print Screen"]);
        assert_eq!(keycap_labels("MouseBack"), vec!["Mouse 4"]);
        assert_eq!(keycap_labels("NumpadAdd"), vec!["Num +"]);
    }
}
