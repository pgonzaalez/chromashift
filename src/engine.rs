use crate::config::{config_file_path, load_or_default, save_to_path};
use crate::displays::resolve_connected_target;
use crate::lut::build_gamma_ramp;
use crate::matching::{resolve_foreground, ResolvedColor};
use crate::models::{
    ActiveColorSource, AppColorMode, AppConfig, ColorAdjustments, ForegroundApp, MonitorAssignment,
    RuntimeState,
};
use crate::platform::{
    backend_status, create_gamma_controller, create_process_monitor, create_vibrance_controller,
    GammaController, ProcessMonitor, VibranceController,
};
use crate::schedule::{
    local_minutes_now, next_switch_hhmm, period_at, profile_id_for_period, targets_display,
    SchedulePeriod,
};
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

pub struct EngineInner {
    pub config_path: PathBuf,
    pub config: AppConfig,
    pub active_profile_id: String,
    pub active_rule_id: Option<String>,
    pub active_source: ActiveColorSource,
    pub auto_switch: bool,
    pub foreground: Option<ForegroundApp>,
    pub last_error: Option<String>,
    pub gamma: Box<dyn GammaController>,
    pub vibrance: Box<dyn VibranceController>,
    pub processes: Box<dyn ProcessMonitor>,
    pub previewing: bool,
    pub applied_adjustments: ColorAdjustments,
    pub last_schedule_period: Option<SchedulePeriod>,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Mutex<EngineInner>>,
}

impl Engine {
    pub fn initialize() -> Result<(Self, Receiver<ForegroundApp>), String> {
        Self::initialize_in(crate::paths::default_config_dir())
    }

    pub fn initialize_in(config_dir: PathBuf) -> Result<(Self, Receiver<ForegroundApp>), String> {
        std::fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;
        let config_path = config_file_path(&config_dir);
        let config = load_or_default(&config_dir);

        let mut gamma = create_gamma_controller();
        let mut vibrance = create_vibrance_controller();
        let mut processes = create_process_monitor();

        let _ = gamma.capture_original();
        let _ = vibrance.capture_original();
        let target =
            resolve_connected_target(&gamma.displays(), &config.settings.target_display_id);
        let _ = gamma.set_target_display(&target);

        let (tx, rx) = mpsc::channel();
        let _ = processes.start_watching(tx);

        let default_id = config.settings.default_profile_id.clone();
        let auto_switch = config.settings.auto_switch;
        let engine = Self {
            inner: Arc::new(Mutex::new(EngineInner {
                config_path,
                config,
                active_profile_id: default_id,
                active_rule_id: None,
                active_source: ActiveColorSource::Desktop,
                auto_switch,
                foreground: processes.current_foreground(),
                last_error: None,
                gamma,
                vibrance,
                processes,
                previewing: false,
                applied_adjustments: ColorAdjustments::default(),
                last_schedule_period: None,
            })),
        };

        engine.apply_startup_profile()?;
        Ok((engine, rx))
    }

    fn apply_startup_profile(&self) -> Result<(), String> {
        let mut inner = self.inner.lock();
        if inner.config.settings.bypass {
            return apply_bypass_locked(&mut inner);
        }
        reapply_saved_monitors_locked(&mut inner)?;
        if inner.config.schedule.enabled {
            apply_schedule_locked(&mut inner, true)?;
        }
        if inner.auto_switch && inner.foreground.is_some() {
            return apply_for_foreground_locked(&mut inner);
        }
        if inner
            .config
            .assignment_for(&inner.gamma.target_display())
            .is_some()
        {
            sync_active_from_target_locked(&mut inner);
            return Ok(());
        }
        let default_id = inner.config.settings.default_profile_id.clone();
        inner.active_rule_id = None;
        inner.active_source = ActiveColorSource::Desktop;
        apply_profile_locked(&mut inner, &default_id)
    }

    pub fn snapshot(&self) -> RuntimeState {
        let inner = self.inner.lock();
        let now = local_minutes_now();
        let period = period_at(&inner.config.schedule, now);
        RuntimeState {
            config: inner.config.clone(),
            active_profile_id: inner.active_profile_id.clone(),
            active_rule_id: inner.active_rule_id.clone(),
            active_source: inner.active_source,
            auto_switch: inner.auto_switch,
            foreground: inner.foreground.clone(),
            backend: backend_status(inner.gamma.as_ref(), inner.vibrance.as_ref()),
            last_error: inner.last_error.clone(),
            applied_adjustments: inner.applied_adjustments.clone(),
            applied_display_id: inner.gamma.target_display(),
            bypass: inner.config.settings.bypass,
            schedule_period: period.map(|value| value.as_str().to_string()),
            schedule_next_switch: next_switch_hhmm(&inner.config.schedule, now),
        }
    }

    pub fn save_config(&self, config: AppConfig) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        let previous_bypass = inner.config.settings.bypass;
        inner.config = config.sanitize();
        inner.auto_switch = inner.config.settings.auto_switch;
        save_to_path(&inner.config_path, &inner.config).map_err(|e| e.to_string())?;
        if inner.config.settings.bypass {
            apply_bypass_locked(&mut inner)?;
        } else if previous_bypass {
            reapply_all_assignments_locked(&mut inner)?;
        } else if inner.config.schedule.enabled {
            apply_schedule_locked(&mut inner, true)?;
            if inner.auto_switch {
                apply_for_foreground_locked(&mut inner)?;
            }
        } else if inner.auto_switch {
            apply_for_foreground_locked(&mut inner)?;
        } else {
            reapply_current_locked(&mut inner)?;
        }
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn apply_profile(&self, profile_id: &str) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        inner.active_rule_id = None;
        inner.active_source = ActiveColorSource::Manual;
        apply_profile_locked(&mut inner, profile_id)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn preview_adjustments(
        &self,
        _adjustments: ColorAdjustments,
    ) -> Result<RuntimeState, String> {
        // Hardware gamma is never written from a live preview. The UI renders
        // pending brightness/contrast/gamma/temperature locally until Confirm.
        Ok(self.snapshot())
    }

    pub fn end_preview(&self) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn confirm_color(
        &self,
        adjustments: ColorAdjustments,
        display_id: String,
    ) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        let resolved = resolve_connected_target(&inner.gamma.displays(), &display_id);
        inner.gamma.set_target_display(&resolved)?;
        inner.config.settings.target_display_id = resolved.clone();
        inner.active_rule_id = None;
        inner.active_source = ActiveColorSource::Manual;
        inner.active_profile_id.clear();
        apply_adjustments_to_display_locked(
            &mut inner,
            &resolved,
            &adjustments,
            "",
            ActiveColorSource::Manual,
        )?;
        persist_locked(&inner)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn revert_display(
        &self,
        display_id: String,
        adjustments: ColorAdjustments,
        profile_id: String,
    ) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        let resolved = resolve_connected_target(&inner.gamma.displays(), &display_id);
        inner.gamma.set_target_display(&resolved)?;
        inner.config.settings.target_display_id = resolved.clone();
        let source = if profile_id.is_empty() {
            ActiveColorSource::Manual
        } else {
            ActiveColorSource::Desktop
        };
        inner.active_profile_id = profile_id.clone();
        inner.active_source = source;
        inner.active_rule_id = None;
        apply_adjustments_to_display_locked(
            &mut inner,
            &resolved,
            &adjustments,
            &profile_id,
            source,
        )?;
        persist_locked(&inner)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn reset_default(&self) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        inner.active_rule_id = None;
        inner.active_source = ActiveColorSource::Desktop;
        let default_id = inner.config.settings.default_profile_id.clone();
        apply_profile_locked(&mut inner, &default_id)?;
        persist_locked(&inner)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn reset_all_displays(&self) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        inner.config.settings.bypass = false;
        let displays = inner.gamma.displays();
        let neutral = ColorAdjustments::default();
        for display in displays {
            apply_adjustments_to_display_locked(
                &mut inner,
                &display.id,
                &neutral,
                "default",
                ActiveColorSource::Desktop,
            )?;
        }
        inner.active_profile_id = "default".into();
        inner.active_rule_id = None;
        inner.active_source = ActiveColorSource::Desktop;
        persist_locked(&inner)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn set_bypass(&self, enabled: bool) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        inner.config.settings.bypass = enabled;
        persist_locked(&inner)?;
        if enabled {
            apply_bypass_locked(&mut inner)?;
        } else {
            reapply_all_assignments_locked(&mut inner)?;
            if inner.config.schedule.enabled {
                apply_schedule_locked(&mut inner, true)?;
            }
            if inner.auto_switch {
                apply_for_foreground_locked(&mut inner)?;
            }
        }
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn toggle_bypass(&self) -> Result<RuntimeState, String> {
        let enabled = {
            let inner = self.inner.lock();
            !inner.config.settings.bypass
        };
        self.set_bypass(enabled)
    }

    pub fn set_auto_switch(&self, enabled: bool) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.auto_switch = enabled;
        inner.config.settings.auto_switch = enabled;
        persist_locked(&inner)?;
        if enabled && !inner.config.settings.bypass {
            apply_for_foreground_locked(&mut inner)?;
        }
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn toggle_auto_switch(&self) -> Result<RuntimeState, String> {
        let enabled = {
            let inner = self.inner.lock();
            !inner.auto_switch
        };
        self.set_auto_switch(enabled)
    }

    pub fn handle_foreground(&self, app: ForegroundApp) -> Result<Option<RuntimeState>, String> {
        let mut inner = self.inner.lock();
        inner.foreground = Some(app);
        if inner.previewing || !inner.auto_switch || inner.config.settings.bypass {
            drop(inner);
            return Ok(Some(self.snapshot()));
        }
        apply_for_foreground_locked(&mut inner)?;
        drop(inner);
        Ok(Some(self.snapshot()))
    }

    pub fn tick_schedule(&self) -> Result<Option<RuntimeState>, String> {
        let mut inner = self.inner.lock();
        if inner.previewing || inner.config.settings.bypass || !inner.config.schedule.enabled {
            return Ok(None);
        }
        let now = local_minutes_now();
        let Some(period) = period_at(&inner.config.schedule, now) else {
            return Ok(None);
        };
        if inner.last_schedule_period == Some(period) {
            return Ok(None);
        }
        apply_schedule_locked(&mut inner, false)?;
        persist_locked(&inner)?;
        drop(inner);
        Ok(Some(self.snapshot()))
    }

    pub fn list_processes(&self) -> Vec<crate::models::ProcessInfo> {
        let inner = self.inner.lock();
        inner.processes.list_processes()
    }

    pub fn restore_on_exit(&self) {
        let mut inner = self.inner.lock();
        if inner.config.settings.restore_on_exit {
            let _ = inner.gamma.restore();
            let _ = inner.vibrance.restore();
        }
    }

    pub fn curve_preview(&self, adjustments: ColorAdjustments) -> Vec<[f32; 3]> {
        crate::lut::ramp_to_preview_points(&build_gamma_ramp(&adjustments))
    }

    pub fn config(&self) -> AppConfig {
        self.inner.lock().config.clone()
    }

    pub fn import_config(&self, config: AppConfig) -> Result<RuntimeState, String> {
        self.save_config(config)
    }

    pub fn set_preview_foreground(&self, app: ForegroundApp) -> Result<RuntimeState, String> {
        self.handle_foreground(app)?;
        Ok(self.snapshot())
    }
}

enum ForegroundDecision {
    Profile {
        rule_id: String,
        profile_id: String,
    },
    Custom {
        rule_id: String,
        adjustments: ColorAdjustments,
    },
    Desktop(String),
}

fn persist_locked(inner: &EngineInner) -> Result<(), String> {
    save_to_path(&inner.config_path, &inner.config).map_err(|e| e.to_string())
}

fn apply_for_foreground_locked(inner: &mut EngineInner) -> Result<(), String> {
    if inner.config.settings.bypass {
        return apply_bypass_locked(inner);
    }
    let path = inner
        .foreground
        .as_ref()
        .map(|fg| fg.path.clone())
        .unwrap_or_default();
    let default_id = inner.config.settings.default_profile_id.clone();
    let decision = match resolve_foreground(&path, &inner.config.app_rules, &default_id) {
        ResolvedColor::RuleProfile {
            rule_id,
            profile_id,
        } => ForegroundDecision::Profile {
            rule_id: rule_id.to_string(),
            profile_id: profile_id.to_string(),
        },
        ResolvedColor::RuleCustom {
            rule_id,
            adjustments,
        } => ForegroundDecision::Custom {
            rule_id: rule_id.to_string(),
            adjustments: adjustments.clone(),
        },
        ResolvedColor::Desktop(profile_id) => ForegroundDecision::Desktop(profile_id.to_string()),
    };

    match decision {
        ForegroundDecision::Profile {
            rule_id,
            profile_id,
        } => {
            inner.active_rule_id = Some(rule_id);
            inner.active_source = ActiveColorSource::Profile;
            apply_profile_locked(inner, &profile_id)
        }
        ForegroundDecision::Custom {
            rule_id,
            adjustments,
        } => {
            inner.active_rule_id = Some(rule_id);
            inner.active_source = ActiveColorSource::Custom;
            inner.active_profile_id.clear();
            let display_id = inner.gamma.target_display();
            apply_adjustments_to_display_locked(
                inner,
                &display_id,
                &adjustments,
                "",
                ActiveColorSource::Custom,
            )
        }
        ForegroundDecision::Desktop(profile_id) => {
            inner.active_rule_id = None;
            inner.active_source = ActiveColorSource::Desktop;
            apply_profile_locked(inner, &profile_id)
        }
    }
}

fn reapply_current_locked(inner: &mut EngineInner) -> Result<(), String> {
    match inner.active_source {
        ActiveColorSource::Custom => {
            let rule_id = inner.active_rule_id.clone();
            let adjustments = rule_id.as_ref().and_then(|id| {
                inner.config.app_rules.iter().find_map(|rule| {
                    if &rule.id == id && rule.enabled && rule.color_mode == AppColorMode::Custom {
                        Some(rule.adjustments.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(adjustments) = adjustments {
                let display_id = inner.gamma.target_display();
                apply_adjustments_to_display_locked(
                    inner,
                    &display_id,
                    &adjustments,
                    "",
                    ActiveColorSource::Custom,
                )
            } else {
                apply_for_foreground_locked(inner)
            }
        }
        ActiveColorSource::Profile | ActiveColorSource::Desktop | ActiveColorSource::Manual => {
            if inner.active_source == ActiveColorSource::Manual {
                let display_id = inner.gamma.target_display();
                if let Some(assignment) = inner.config.assignment_for(&display_id).cloned() {
                    return apply_adjustments_to_display_locked(
                        inner,
                        &display_id,
                        &assignment.adjustments,
                        &assignment.profile_id,
                        assignment.source,
                    );
                }
                let adjustments = inner.applied_adjustments.clone();
                return apply_adjustments_to_display_locked(
                    inner,
                    &display_id,
                    &adjustments,
                    "",
                    ActiveColorSource::Manual,
                );
            }
            if inner
                .config
                .profile_by_id(&inner.active_profile_id)
                .is_none()
            {
                inner.active_rule_id = None;
                inner.active_source = ActiveColorSource::Desktop;
                let default_id = inner.config.settings.default_profile_id.clone();
                apply_profile_locked(inner, &default_id)
            } else {
                let id = inner.active_profile_id.clone();
                apply_profile_locked(inner, &id)
            }
        }
    }
}

fn apply_profile_locked(inner: &mut EngineInner, profile_id: &str) -> Result<(), String> {
    let profile = inner
        .config
        .profile_by_id(profile_id)
        .cloned()
        .unwrap_or_else(|| inner.config.default_profile());
    inner.active_profile_id = profile.id.clone();
    let display_id = inner.gamma.target_display();
    apply_adjustments_to_display_locked(
        inner,
        &display_id,
        &profile.adjustments,
        &profile.id,
        inner.active_source,
    )
}

fn apply_adjustments_to_display_locked(
    inner: &mut EngineInner,
    display_id: &str,
    adjustments: &ColorAdjustments,
    profile_id: &str,
    source: ActiveColorSource,
) -> Result<(), String> {
    let clamped = adjustments.clone().clamped();
    inner.config.upsert_assignment(MonitorAssignment {
        display_id: display_id.to_string(),
        profile_id: profile_id.to_string(),
        adjustments: clamped.clone(),
        source,
    });
    if inner.gamma.target_display() == display_id {
        inner.applied_adjustments = clamped.clone();
    }
    if inner.config.settings.bypass {
        return Ok(());
    }
    write_display_ramp_locked(inner, display_id, &clamped)
}

fn write_display_ramp_locked(
    inner: &mut EngineInner,
    display_id: &str,
    adjustments: &ColorAdjustments,
) -> Result<(), String> {
    let clamped = adjustments.clone().clamped();
    let ramp = build_gamma_ramp(&clamped);
    let mut errors = Vec::new();
    let write = if inner.gamma.target_display() == display_id {
        inner.gamma.apply_ramp(&ramp)
    } else {
        inner.gamma.apply_ramp_to(display_id, &ramp)
    };
    if let Err(err) = write {
        errors.push(err);
    }
    if inner.gamma.target_display() == display_id {
        if let Err(err) = inner.vibrance.apply_vibrance(clamped.vibrance) {
            errors.push(err);
        }
        inner.applied_adjustments = clamped;
    }
    finish_apply(inner, errors)
}

fn apply_bypass_locked(inner: &mut EngineInner) -> Result<(), String> {
    let displays = inner.gamma.displays();
    let mut errors = Vec::new();
    for display in displays {
        if let Err(err) = inner.gamma.restore_display(&display.id) {
            errors.push(err);
        }
    }
    if let Err(err) = inner.vibrance.apply_vibrance(0.0) {
        errors.push(err);
    }
    finish_apply(inner, errors)
}

fn reapply_saved_monitors_locked(inner: &mut EngineInner) -> Result<(), String> {
    let assignments = inner.config.monitor_assignments.clone();
    for assignment in assignments {
        write_display_ramp_locked(inner, &assignment.display_id, &assignment.adjustments)?;
    }
    sync_active_from_target_locked(inner);
    Ok(())
}

fn reapply_all_assignments_locked(inner: &mut EngineInner) -> Result<(), String> {
    if inner.config.monitor_assignments.is_empty() {
        return reapply_current_locked(inner);
    }
    reapply_saved_monitors_locked(inner)
}

fn apply_schedule_locked(inner: &mut EngineInner, force: bool) -> Result<(), String> {
    let now = local_minutes_now();
    let Some(period) = period_at(&inner.config.schedule, now) else {
        inner.last_schedule_period = None;
        return Ok(());
    };
    if !force && inner.last_schedule_period == Some(period) {
        return Ok(());
    }
    let profile_id = profile_id_for_period(&inner.config.schedule, period).to_string();
    let profile = inner
        .config
        .profile_by_id(&profile_id)
        .cloned()
        .unwrap_or_else(|| inner.config.default_profile());
    let displays = inner.gamma.displays();
    for display in displays {
        if !targets_display(&inner.config.schedule, &display.id) {
            continue;
        }
        apply_adjustments_to_display_locked(
            inner,
            &display.id,
            &profile.adjustments,
            &profile.id,
            ActiveColorSource::Desktop,
        )?;
    }
    inner.last_schedule_period = Some(period);
    inner.active_rule_id = None;
    inner.active_source = ActiveColorSource::Desktop;
    inner.active_profile_id = profile.id;
    sync_active_from_target_locked(inner);
    Ok(())
}

fn sync_active_from_target_locked(inner: &mut EngineInner) {
    let display_id = inner.gamma.target_display();
    if let Some(assignment) = inner.config.assignment_for(&display_id).cloned() {
        inner.applied_adjustments = assignment.adjustments;
        if !assignment.profile_id.is_empty() {
            inner.active_profile_id = assignment.profile_id;
        }
        inner.active_source = assignment.source;
    }
}

fn finish_apply(inner: &mut EngineInner, errors: Vec<String>) -> Result<(), String> {
    if errors.is_empty() {
        inner.last_error = None;
        Ok(())
    } else {
        let message = errors.join("; ");
        inner.last_error = Some(message.clone());
        if inner.gamma.available() {
            Err(message)
        } else {
            Ok(())
        }
    }
}
