use crate::models::{resolve_target_display_id, DisplayInfo};

#[allow(dead_code)]
pub fn fallback_display_name(index: usize, language_es: bool) -> String {
    if language_es {
        format!("Pantalla {index}")
    } else {
        format!("Display {index}")
    }
}

#[allow(dead_code)]
pub fn display_label(display: &DisplayInfo, index: usize, language_es: bool) -> String {
    let trimmed = display.name.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case(&display.device_name)
        || trimmed.eq_ignore_ascii_case(&display.id)
        || trimmed.starts_with(r"\\.\DISPLAY")
    {
        fallback_display_name(index, language_es)
    } else {
        trimmed.to_string()
    }
}

pub fn resolve_connected_target(displays: &[DisplayInfo], preferred: &str) -> String {
    resolve_target_display_id(displays, preferred)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitors() -> Vec<DisplayInfo> {
        vec![
            DisplayInfo::stub(r"\\.\DISPLAY1", "Dell U2720Q", true, 0, 0, 2560, 1440),
            DisplayInfo::stub(r"\\.\DISPLAY2", "LG ULTRAGEAR", false, 2560, 0, 1920, 1080),
        ]
    }

    #[test]
    fn saved_monitor_is_kept_when_still_connected() {
        assert_eq!(
            resolve_connected_target(&monitors(), r"\\.\DISPLAY2"),
            r"\\.\DISPLAY2"
        );
    }

    #[test]
    fn disconnected_saved_monitor_falls_back_to_primary() {
        assert_eq!(
            resolve_connected_target(&monitors(), r"\\.\DISPLAY9"),
            r"\\.\DISPLAY1"
        );
    }

    #[test]
    fn empty_preference_uses_primary() {
        assert_eq!(resolve_connected_target(&monitors(), ""), r"\\.\DISPLAY1");
    }

    #[test]
    fn missing_friendly_name_uses_localized_fallback() {
        let display = DisplayInfo::stub(r"\\.\DISPLAY1", r"\\.\DISPLAY1", true, 0, 0, 1920, 1080);
        assert_eq!(display_label(&display, 1, true), "Pantalla 1");
        assert_eq!(display_label(&display, 1, false), "Display 1");
    }
}
