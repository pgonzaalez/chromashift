use crate::models::ScheduleSettings;
use chrono::{Local, Timelike};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulePeriod {
    Day,
    Night,
}

impl SchedulePeriod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Night => "night",
        }
    }
}

/// Parse `HH:MM` into minutes from midnight. Invalid values return `None`.
pub fn parse_hhmm(value: &str) -> Option<u32> {
    let trimmed = value.trim();
    let (hours, minutes) = trimmed.split_once(':')?;
    if hours.len() != 2 || minutes.len() != 2 {
        return None;
    }
    let hours: u32 = hours.parse().ok()?;
    let minutes: u32 = minutes.parse().ok()?;
    if hours > 23 || minutes > 59 {
        return None;
    }
    Some(hours * 60 + minutes)
}

pub fn format_hhmm(minutes: u32) -> String {
    let wrapped = minutes % (24 * 60);
    format!("{:02}:{:02}", wrapped / 60, wrapped % 60)
}

pub fn local_minutes_now() -> u32 {
    let now = Local::now();
    now.hour() * 60 + now.minute()
}

/// Night window may wrap past midnight, e.g. 21:00 → 07:00.
pub fn is_night_window(now_minutes: u32, start: &str, end: &str) -> bool {
    let Some(start_m) = parse_hhmm(start) else {
        return false;
    };
    let Some(end_m) = parse_hhmm(end) else {
        return false;
    };
    if start_m == end_m {
        return false;
    }
    if start_m < end_m {
        now_minutes >= start_m && now_minutes < end_m
    } else {
        now_minutes >= start_m || now_minutes < end_m
    }
}

pub fn period_at(schedule: &ScheduleSettings, now_minutes: u32) -> Option<SchedulePeriod> {
    if !schedule.enabled {
        return None;
    }
    if is_night_window(now_minutes, &schedule.night_start, &schedule.night_end) {
        Some(SchedulePeriod::Night)
    } else {
        Some(SchedulePeriod::Day)
    }
}

pub fn next_switch_hhmm(schedule: &ScheduleSettings, now_minutes: u32) -> Option<String> {
    let period = period_at(schedule, now_minutes)?;
    let start = parse_hhmm(&schedule.night_start)?;
    let end = parse_hhmm(&schedule.night_end)?;
    let target = match period {
        SchedulePeriod::Day => start,
        SchedulePeriod::Night => end,
    };
    Some(format_hhmm(target))
}

pub fn profile_id_for_period(schedule: &ScheduleSettings, period: SchedulePeriod) -> &str {
    match period {
        SchedulePeriod::Day => schedule.day_profile_id.as_str(),
        SchedulePeriod::Night => schedule.night_profile_id.as_str(),
    }
}

pub fn targets_display(schedule: &ScheduleSettings, display_id: &str) -> bool {
    schedule.display_ids.is_empty() || schedule.display_ids.iter().any(|id| id == display_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ScheduleSettings;

    fn overnight() -> ScheduleSettings {
        ScheduleSettings {
            enabled: true,
            day_profile_id: "default".into(),
            night_profile_id: "night".into(),
            night_start: "21:00".into(),
            night_end: "07:00".into(),
            display_ids: Vec::new(),
        }
    }

    #[test]
    fn parses_valid_clock_times() {
        assert_eq!(parse_hhmm("21:00"), Some(21 * 60));
        assert_eq!(parse_hhmm("07:00"), Some(7 * 60));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("9:00"), None);
        assert_eq!(parse_hhmm("ab:cd"), None);
    }

    #[test]
    fn overnight_window_wraps_midnight() {
        assert!(is_night_window(21 * 60, "21:00", "07:00"));
        assert!(is_night_window(23 * 60 + 30, "21:00", "07:00"));
        assert!(is_night_window(0, "21:00", "07:00"));
        assert!(is_night_window(6 * 60 + 59, "21:00", "07:00"));
        assert!(!is_night_window(7 * 60, "21:00", "07:00"));
        assert!(!is_night_window(12 * 60, "21:00", "07:00"));
        assert!(!is_night_window(20 * 60 + 59, "21:00", "07:00"));
    }

    #[test]
    fn daytime_window_does_not_wrap() {
        assert!(is_night_window(10 * 60, "09:00", "17:00"));
        assert!(!is_night_window(8 * 60, "09:00", "17:00"));
        assert!(!is_night_window(17 * 60, "09:00", "17:00"));
    }

    #[test]
    fn disabled_schedule_has_no_period() {
        let mut schedule = overnight();
        schedule.enabled = false;
        assert_eq!(period_at(&schedule, 22 * 60), None);
        assert_eq!(next_switch_hhmm(&schedule, 22 * 60), None);
    }

    #[test]
    fn next_switch_points_at_the_opposite_boundary() {
        let schedule = overnight();
        assert_eq!(period_at(&schedule, 22 * 60), Some(SchedulePeriod::Night));
        assert_eq!(
            next_switch_hhmm(&schedule, 22 * 60).as_deref(),
            Some("07:00")
        );
        assert_eq!(period_at(&schedule, 10 * 60), Some(SchedulePeriod::Day));
        assert_eq!(
            next_switch_hhmm(&schedule, 10 * 60).as_deref(),
            Some("21:00")
        );
    }

    #[test]
    fn empty_display_list_targets_every_monitor() {
        let schedule = overnight();
        assert!(targets_display(&schedule, r"\\.\DISPLAY1"));
        let mut limited = overnight();
        limited.display_ids = vec![r"\\.\DISPLAY2".into()];
        assert!(!targets_display(&limited, r"\\.\DISPLAY1"));
        assert!(targets_display(&limited, r"\\.\DISPLAY2"));
    }
}
