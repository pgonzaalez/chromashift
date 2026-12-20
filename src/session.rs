use crate::displays::resolve_connected_target;
use crate::models::{ColorAdjustments, DisplayInfo, RuntimeState};
use crate::safety::{is_extreme_adjustments, SAFETY_COUNTDOWN_SECONDS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Color,
    PerApp,
    Profiles,
    Schedule,
    Keys,
    Settings,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub adjustments: ColorAdjustments,
    pub display_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetySession {
    pub display_id: String,
    pub previous_adjustments: ColorAdjustments,
    pub previous_profile_id: String,
    pub seconds_left: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub view: View,
    pub draft: ColorAdjustments,
    pub draft_display_id: String,
    pub past: Vec<HistoryEntry>,
    pub future: Vec<HistoryEntry>,
    pub safety: Option<SafetySession>,
}

impl Session {
    pub fn from_state(state: &RuntimeState) -> Self {
        let display_id =
            resolve_connected_target(&state.backend.displays, &state.applied_display_id);
        Self {
            view: View::Color,
            draft: state.applied_adjustments.clone(),
            draft_display_id: display_id,
            past: Vec::new(),
            future: Vec::new(),
            safety: None,
        }
    }

    pub fn applied_for_draft_display(&self, state: &RuntimeState) -> ColorAdjustments {
        if let Some(assignment) = state.config.assignment_for(&self.draft_display_id) {
            return assignment.adjustments.clone();
        }
        if self.draft_display_id == state.applied_display_id {
            return state.applied_adjustments.clone();
        }
        ColorAdjustments::default()
    }

    pub fn has_pending(&self, state: &RuntimeState) -> bool {
        let applied = self.applied_for_draft_display(state);
        self.draft != applied || self.draft_display_id != state.applied_display_id
    }

    pub fn record_history(&mut self) {
        self.past.push(HistoryEntry {
            adjustments: self.draft.clone(),
            display_id: self.draft_display_id.clone(),
        });
        if self.past.len() > 50 {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub fn set_draft(&mut self, next: ColorAdjustments) {
        self.record_history();
        self.draft = next.clamped();
    }

    pub fn select_display(&mut self, state: &RuntimeState, display_id: &str) {
        if !self.has_pending(state) {
            self.record_history();
            if let Some(assignment) = state.config.assignment_for(display_id) {
                self.draft = assignment.adjustments.clone();
            } else {
                self.draft = ColorAdjustments::default();
            }
        }
        self.draft_display_id = display_id.to_string();
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.past.pop() else {
            return false;
        };
        self.future.insert(
            0,
            HistoryEntry {
                adjustments: self.draft.clone(),
                display_id: self.draft_display_id.clone(),
            },
        );
        self.draft = previous.adjustments;
        self.draft_display_id = previous.display_id;
        true
    }

    pub fn redo(&mut self) -> bool {
        if self.future.is_empty() {
            return false;
        }
        let next = self.future.remove(0);
        self.past.push(HistoryEntry {
            adjustments: self.draft.clone(),
            display_id: self.draft_display_id.clone(),
        });
        self.draft = next.adjustments;
        self.draft_display_id = next.display_id;
        true
    }

    pub fn discard(&mut self, state: &RuntimeState) {
        let applied_id =
            resolve_connected_target(&state.backend.displays, &state.applied_display_id);
        self.draft_display_id = applied_id.clone();
        self.draft = state
            .config
            .assignment_for(&applied_id)
            .map(|assignment| assignment.adjustments.clone())
            .unwrap_or_else(|| state.applied_adjustments.clone());
    }

    pub fn begin_safety_if_needed(
        &mut self,
        previous_adjustments: ColorAdjustments,
        previous_profile_id: String,
        display_id: String,
        applied: &ColorAdjustments,
    ) {
        if is_extreme_adjustments(applied) {
            self.safety = Some(SafetySession {
                display_id,
                previous_adjustments,
                previous_profile_id,
                seconds_left: SAFETY_COUNTDOWN_SECONDS,
            });
        } else {
            self.safety = None;
        }
    }

    pub fn tick_safety(&mut self) -> bool {
        let Some(safety) = self.safety.as_mut() else {
            return false;
        };
        if safety.seconds_left == 0 {
            return true;
        }
        safety.seconds_left -= 1;
        safety.seconds_left == 0
    }

    pub fn keep_safety(&mut self) {
        self.safety = None;
    }

    pub fn sync_from_applied(&mut self, state: &RuntimeState, previous: Option<&HistoryEntry>) {
        let applied_changed = previous
            .map(|entry| {
                entry.display_id != state.applied_display_id
                    || entry.adjustments != state.applied_adjustments
            })
            .unwrap_or(true);
        if !applied_changed {
            return;
        }
        let draft_was_clean = previous
            .map(|entry| {
                self.draft == entry.adjustments && self.draft_display_id == entry.display_id
            })
            .unwrap_or(true);
        if draft_was_clean {
            self.draft = state.applied_adjustments.clone();
            self.draft_display_id =
                resolve_connected_target(&state.backend.displays, &state.applied_display_id);
        }
    }
}

pub fn display_title(display: &DisplayInfo, index: usize, language_es: bool) -> String {
    crate::displays::display_label(display, index, language_es)
}

pub fn display_resolution(display: &DisplayInfo) -> String {
    format!("{}×{}", display.width.max(0), display.height.max(0))
}

pub fn adjustments_equal(a: &ColorAdjustments, b: &ColorAdjustments) -> bool {
    a == b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppConfig, BackendStatus, ColorAdjustments, RuntimeState};

    fn sample_state() -> RuntimeState {
        RuntimeState {
            config: AppConfig::default(),
            active_profile_id: "default".into(),
            active_rule_id: None,
            active_source: crate::models::ActiveColorSource::Desktop,
            auto_switch: true,
            foreground: None,
            backend: BackendStatus {
                platform: "linux".into(),
                gamma_available: false,
                gamma_detail: String::new(),
                displays: vec![
                    DisplayInfo::stub(r"\\.\DISPLAY1", "Primary", true, 0, 0, 1920, 1080),
                    DisplayInfo::stub(r"\\.\DISPLAY2", "Side", false, 1920, 0, 2560, 1440),
                ],
                gpu_backends: Vec::new(),
            },
            last_error: None,
            applied_adjustments: ColorAdjustments::default(),
            applied_display_id: r"\\.\DISPLAY1".into(),
            bypass: false,
            schedule_period: None,
            schedule_next_switch: None,
        }
    }

    #[test]
    fn draft_changes_are_pending_until_discarded() {
        let state = sample_state();
        let mut session = Session::from_state(&state);
        assert!(!session.has_pending(&state));
        session.set_draft(ColorAdjustments {
            brightness: 0.8,
            ..ColorAdjustments::default()
        });
        assert!(session.has_pending(&state));
        session.discard(&state);
        assert!(!session.has_pending(&state));
    }

    #[test]
    fn undo_and_redo_restore_draft_history() {
        let state = sample_state();
        let mut session = Session::from_state(&state);
        session.set_draft(ColorAdjustments {
            gamma: 1.2,
            ..ColorAdjustments::default()
        });
        session.set_draft(ColorAdjustments {
            gamma: 1.4,
            ..ColorAdjustments::default()
        });
        assert!(session.undo());
        assert!((session.draft.gamma - 1.2).abs() < f32::EPSILON);
        assert!(session.redo());
        assert!((session.draft.gamma - 1.4).abs() < f32::EPSILON);
    }

    #[test]
    fn extreme_apply_starts_fifteen_second_guard() {
        let mut session = Session::from_state(&sample_state());
        session.begin_safety_if_needed(
            ColorAdjustments::default(),
            "default".into(),
            r"\\.\DISPLAY1".into(),
            &ColorAdjustments {
                brightness: 0.45,
                ..ColorAdjustments::default()
            },
        );
        let safety = session.safety.as_ref().unwrap();
        assert_eq!(safety.seconds_left, 15);
        for _ in 0..14 {
            assert!(!session.tick_safety());
        }
        assert!(session.tick_safety());
    }

    #[test]
    fn selecting_another_monitor_loads_its_saved_assignment() {
        let mut state = sample_state();
        state
            .config
            .upsert_assignment(crate::models::MonitorAssignment {
                display_id: r"\\.\DISPLAY2".into(),
                profile_id: "night".into(),
                adjustments: ColorAdjustments {
                    temperature: 4200,
                    ..ColorAdjustments::default()
                },
                source: crate::models::ActiveColorSource::Desktop,
            });
        let mut session = Session::from_state(&state);
        session.select_display(&state, r"\\.\DISPLAY2");
        assert_eq!(session.draft.temperature, 4200);
        assert_eq!(session.draft_display_id, r"\\.\DISPLAY2");
        assert!(session.has_pending(&state));
    }
}
