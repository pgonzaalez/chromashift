use crate::config::{config_file_path, load_or_default, save_to_path};
use crate::crashlog::log_error;
use crate::displays::resolve_connected_target;
use crate::lut::build_gamma_ramp;
use crate::models::{
    ActiveColorSource, AppColorMode, AppConfig, ColorAdjustments, ForegroundApp, MonitorAssignment,
    RuntimeState,
};
use crate::platform::{
    backend_status, create_gamma_controller, create_process_monitor, create_vibrance_controller,
    GammaController, ProcessMonitor, VibranceController,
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
        let auto_switch = false;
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
        if inner
            .config
            .assignment_for(&inner.gamma.target_display())
            .is_some()
        {
            sync_active_from_target_locked(&mut inner);
            return Ok(());
        }
        if inner.active_rule_id.is_some() {
            return Ok(());
        }
        let default_id = inner.config.settings.default_profile_id.clone();
        inner.active_rule_id = None;
        inner.active_source = ActiveColorSource::Desktop;
        apply_profile_locked(&mut inner, &default_id, true)
    }

    pub fn snapshot(&self) -> RuntimeState {
        let inner = self.inner.lock();
        RuntimeState {
            config: inner.config.clone(),
            active_profile_id: inner.active_profile_id.clone(),
            active_rule_id: inner.active_rule_id.clone(),
            active_source: inner.active_source,
            auto_switch: false,
            foreground: inner.foreground.clone(),
            backend: backend_status(inner.gamma.as_ref(), inner.vibrance.as_ref()),
            last_error: inner.last_error.clone(),
            applied_adjustments: inner.applied_adjustments.clone(),
            applied_display_id: inner.gamma.target_display(),
            bypass: inner.config.settings.bypass,
            schedule_period: None,
            schedule_next_switch: None,
        }
    }

    pub fn save_config(&self, config: AppConfig) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        let previous_bypass = inner.config.settings.bypass;
        inner.config = config.sanitize();
        inner.auto_switch = false;
        save_to_path(&inner.config_path, &inner.config).map_err(|e| e.to_string())?;
        if inner.config.settings.bypass {
            apply_bypass_locked(&mut inner)?;
        } else if previous_bypass {
            reapply_all_assignments_locked(&mut inner)?;
        } else {
            reapply_current_locked(&mut inner)?;
        }
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn apply_profile(&self, profile_id: &str) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        disable_bypass_locked(&mut inner)?;
        inner.active_rule_id = None;
        inner.active_source = ActiveColorSource::Manual;
        apply_profile_locked(&mut inner, profile_id, true)?;
        persist_locked(&inner)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn preview_adjustments(
        &self,
        adjustments: ColorAdjustments,
        display_id: String,
    ) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        disable_bypass_locked(&mut inner)?;
        inner.previewing = true;
        let resolved = resolve_connected_target(&inner.gamma.displays(), &display_id);
        inner.gamma.set_target_display(&resolved)?;
        write_preview_locked(&mut inner, &resolved, &adjustments)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn end_preview(&self) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        if inner.previewing {
            inner.previewing = false;
            restore_committed_locked(&mut inner)?;
        }
        drop(inner);
        Ok(self.snapshot())
    }

    /// Save a new color configuration into a custom profile and apply it to
    /// the target display. Built-in profiles are read-only, so their color
    /// configurations never change.
    pub fn confirm_profile_color(
        &self,
        profile_id: &str,
        adjustments: ColorAdjustments,
        display_id: String,
    ) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        let Some(profile) = inner.config.profile_by_id(profile_id).cloned() else {
            return Err("Profile not found.".into());
        };
        if crate::profiles::is_builtin_profile(&profile) {
            return Err("Built-in profiles cannot be edited.".into());
        }
        inner.previewing = false;
        disable_bypass_locked(&mut inner)?;
        let resolved = resolve_connected_target(&inner.gamma.displays(), &display_id);
        inner.gamma.set_target_display(&resolved)?;
        inner.config.settings.target_display_id = resolved.clone();
        let clamped = adjustments.clamped();
        if let Some(profile) = inner
            .config
            .profiles
            .iter_mut()
            .find(|profile| profile.id == profile_id)
        {
            profile.adjustments = clamped.clone();
        }
        inner.active_profile_id = profile_id.to_string();
        inner.active_rule_id = None;
        inner.active_source = ActiveColorSource::Manual;
        apply_adjustments_to_display_locked(
            &mut inner,
            &resolved,
            &clamped,
            profile_id,
            ActiveColorSource::Manual,
            true,
        )?;
        persist_locked(&inner)?;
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
        disable_bypass_locked(&mut inner)?;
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
            true,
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
        if let Some(profile) = inner
            .config
            .profiles
            .iter_mut()
            .find(|profile| profile.id == profile_id)
        {
            if !crate::profiles::is_builtin_profile(profile) {
                profile.adjustments = adjustments.clone().clamped();
            }
        }
        inner.active_profile_id = profile_id.clone();
        inner.active_source = source;
        inner.active_rule_id = None;
        apply_adjustments_to_display_locked(
            &mut inner,
            &resolved,
            &adjustments,
            &profile_id,
            source,
            true,
        )?;
        persist_locked(&inner)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn reset_default(&self) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        disable_bypass_locked(&mut inner)?;
        inner.active_rule_id = None;
        inner.active_source = ActiveColorSource::Desktop;
        let default_id = inner.config.settings.default_profile_id.clone();
        apply_profile_locked(&mut inner, &default_id, true)?;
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
                true,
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

    pub fn set_auto_switch(&self, _enabled: bool) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.auto_switch = false;
        inner.config.settings.auto_switch = false;
        persist_locked(&inner)?;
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
        drop(inner);
        Ok(Some(self.snapshot()))
    }

    pub fn tick_schedule(&self) -> Result<Option<RuntimeState>, String> {
        // Schedule overrides are disabled; leftover JSON settings must not change color.
        Ok(None)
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

    #[cfg(test)]
    pub fn debug_current_ramp(&self, display_id: &str) -> Option<crate::models::GammaRamp> {
        self.inner.lock().gamma.current_ramp(display_id)
    }
}

#[cfg(test)]
pub fn lock_engine_tests() -> parking_lot::MutexGuard<'static, ()> {
    static LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    LOCK.lock()
}

fn persist_locked(inner: &EngineInner) -> Result<(), String> {
    save_to_path(&inner.config_path, &inner.config).map_err(|e| e.to_string())
}

fn disable_bypass_locked(inner: &mut EngineInner) -> Result<(), String> {
    if inner.config.settings.bypass {
        inner.config.settings.bypass = false;
    }
    Ok(())
}

fn restore_committed_locked(inner: &mut EngineInner) -> Result<(), String> {
    if inner.config.settings.bypass {
        return apply_bypass_locked(inner);
    }
    if !inner.config.monitor_assignments.is_empty() {
        reapply_saved_monitors_locked(inner)?;
        return Ok(());
    }
    let display_id = inner.gamma.target_display();
    let adjustments = inner.applied_adjustments.clone();
    write_display_color_locked(inner, &display_id, &adjustments)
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
                    false,
                )
            } else {
                restore_committed_locked(inner)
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
                        true,
                    );
                }
                let adjustments = inner.applied_adjustments.clone();
                return apply_adjustments_to_display_locked(
                    inner,
                    &display_id,
                    &adjustments,
                    "",
                    ActiveColorSource::Manual,
                    true,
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
                apply_profile_locked(inner, &default_id, true)
            } else {
                let id = inner.active_profile_id.clone();
                apply_profile_locked(inner, &id, true)
            }
        }
    }
}

fn apply_profile_locked(
    inner: &mut EngineInner,
    profile_id: &str,
    persist_assignment: bool,
) -> Result<(), String> {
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
        persist_assignment,
    )
}

fn apply_adjustments_to_display_locked(
    inner: &mut EngineInner,
    display_id: &str,
    adjustments: &ColorAdjustments,
    profile_id: &str,
    source: ActiveColorSource,
    persist_assignment: bool,
) -> Result<(), String> {
    let clamped = adjustments.clone().clamped();
    if persist_assignment {
        inner.config.upsert_assignment(MonitorAssignment {
            display_id: display_id.to_string(),
            profile_id: profile_id.to_string(),
            adjustments: clamped.clone(),
            source,
        });
    }
    if inner.gamma.target_display() == display_id {
        inner.applied_adjustments = clamped.clone();
    }
    if inner.config.settings.bypass {
        return Ok(());
    }
    write_display_color_locked(inner, display_id, &clamped)
}

fn write_preview_locked(
    inner: &mut EngineInner,
    display_id: &str,
    adjustments: &ColorAdjustments,
) -> Result<(), String> {
    let clamped = adjustments.clone().clamped();
    write_display_color_locked(inner, display_id, &clamped)
}

fn write_display_color_locked(
    inner: &mut EngineInner,
    display_id: &str,
    adjustments: &ColorAdjustments,
) -> Result<(), String> {
    let clamped = adjustments.clone().clamped();
    let mut errors = Vec::new();
    let write = if inner.gamma.target_display() == display_id {
        inner.gamma.apply_color(&clamped)
    } else {
        inner.gamma.apply_color_to(display_id, &clamped)
    };
    if let Err(err) = write {
        log_error(&format!("gamma/color apply failed for {display_id}: {err}"));
        errors.push(err);
    }
    if inner.gamma.target_display() == display_id {
        if inner.gamma.uses_magnification() {
            // Saturation is already encoded in the Magnification matrix.
        } else if let Err(err) = inner.vibrance.apply_vibrance(clamped.vibrance) {
            log_error(&format!("vibrance apply failed: {err}"));
        }
        if !inner.previewing {
            inner.applied_adjustments = clamped;
        }
    }
    finish_apply(inner, errors)
}

fn apply_bypass_locked(inner: &mut EngineInner) -> Result<(), String> {
    let displays = inner.gamma.displays();
    let mut errors = Vec::new();
    for display in displays {
        if let Err(err) = inner.gamma.restore_display(&display.id) {
            log_error(&format!("bypass restore failed for {}: {err}", display.id));
            errors.push(err);
        }
    }
    if let Err(err) = inner.vibrance.apply_vibrance(0.0) {
        log_error(&format!("bypass vibrance restore failed: {err}"));
    }
    finish_apply(inner, errors)
}

fn reapply_saved_monitors_locked(inner: &mut EngineInner) -> Result<(), String> {
    let assignments = inner.config.monitor_assignments.clone();
    for assignment in assignments {
        write_display_color_locked(inner, &assignment.display_id, &assignment.adjustments)?;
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
        log_error(&message);
        if inner.gamma.available() {
            Err(message)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::save_to_path;
    use crate::lut::build_gamma_ramp;
    use crate::models::{AppConfig, AppRule, ColorAdjustments, ForegroundApp, MonitorAssignment};

    fn notepad() -> ForegroundApp {
        ForegroundApp {
            pid: 4242,
            name: "notepad.exe".into(),
            path: r"C:\Windows\notepad.exe".into(),
        }
    }

    fn game() -> ForegroundApp {
        ForegroundApp {
            pid: 4343,
            name: "cs2.exe".into(),
            path: r"C:\Games\cs2.exe".into(),
        }
    }

    fn chromashift() -> ForegroundApp {
        ForegroundApp {
            pid: 1,
            name: "chromashift.exe".into(),
            path: r"C:\Users\demo\AppData\Local\ChromaShift\chromashift.exe".into(),
        }
    }

    fn warm() -> ColorAdjustments {
        ColorAdjustments {
            brightness: 0.82,
            temperature: 4200,
            vibrance: 12.0,
            ..ColorAdjustments::default()
        }
    }

    fn assert_hardware_ramp(engine: &Engine, display: &str, adjustments: &ColorAdjustments) {
        let detail = engine.snapshot().backend.gamma_detail;
        if detail.contains("Magnification API") {
            return;
        }
        if let Some(ramp) = engine.debug_current_ramp(display) {
            assert_eq!(ramp, build_gamma_ramp(adjustments));
        }
    }

    #[test]
    fn auto_switch_with_empty_rules_never_resets_manual_adjustments() {
        let _guard = lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        let display = engine.snapshot().backend.displays[0].id.clone();
        engine.confirm_color(warm(), display.clone()).unwrap();
        engine.handle_foreground(notepad()).unwrap();
        engine.handle_foreground(game()).unwrap();
        let state = engine.snapshot();
        assert!(!state.auto_switch);
        assert!(state.config.app_rules.is_empty());
        assert!((state.applied_adjustments.brightness - 0.82).abs() < f32::EPSILON);
        assert_eq!(state.applied_adjustments.temperature, 4200);
        assert_hardware_ramp(&engine, &display, &warm());
    }

    #[test]
    fn startup_with_empty_rules_keeps_saved_manual_assignment() {
        let _guard = lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let path = config_file_path(dir.path());
        // The primary display is not always \\.\DISPLAY1 on multi-monitor
        // systems, so bind the assignment to the engine's resolved target.
        let gamma = crate::platform::create_gamma_controller();
        let target_display = crate::displays::resolve_connected_target(&gamma.displays(), "");
        assert!(!target_display.is_empty());
        let mut config = AppConfig::default();
        config.settings.auto_switch = true;
        config.monitor_assignments.push(MonitorAssignment {
            display_id: target_display,
            profile_id: String::new(),
            adjustments: warm(),
            source: ActiveColorSource::Manual,
        });
        save_to_path(&path, &config).unwrap();
        let (engine, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        let state = engine.snapshot();
        assert!((state.applied_adjustments.brightness - 0.82).abs() < f32::EPSILON);
        engine.handle_foreground(notepad()).unwrap();
        let after = engine.snapshot();
        assert!((after.applied_adjustments.brightness - 0.82).abs() < f32::EPSILON);
        assert_eq!(after.applied_adjustments.temperature, 4200);
    }

    #[test]
    fn chromashift_exe_foreground_event_is_ignored() {
        let _guard = lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        let display = engine.snapshot().backend.displays[0].id.clone();
        let mut config = engine.config();
        config.app_rules.push(AppRule {
            id: "game".into(),
            executable: "cs2.exe".into(),
            profile_id: "gaming".into(),
            ..AppRule::default()
        });
        engine.save_config(config).unwrap();
        engine.confirm_color(warm(), display.clone()).unwrap();
        engine.handle_foreground(chromashift()).unwrap();
        let state = engine.snapshot();
        assert!((state.applied_adjustments.brightness - 0.82).abs() < f32::EPSILON);
        assert_hardware_ramp(&engine, &display, &warm());
    }

    #[test]
    fn leaving_a_matched_app_rule_restores_saved_manual_assignment() {
        let _guard = lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        let display = engine.snapshot().backend.displays[0].id.clone();
        engine.confirm_color(warm(), display.clone()).unwrap();
        let mut config = engine.config();
        config.app_rules.push(AppRule {
            id: "game".into(),
            executable: "cs2.exe".into(),
            color_mode: AppColorMode::Custom,
            adjustments: ColorAdjustments {
                contrast: 1.2,
                vibrance: 70.0,
                ..ColorAdjustments::default()
            },
            ..AppRule::default()
        });
        engine.save_config(config).unwrap();
        engine.handle_foreground(game()).unwrap();
        let matched = engine.snapshot();
        assert!(matched.active_rule_id.is_none());
        assert!((matched.applied_adjustments.brightness - 0.82).abs() < f32::EPSILON);
        engine.handle_foreground(notepad()).unwrap();
        let restored = engine.snapshot();
        assert!(restored.active_rule_id.is_none());
        assert!((restored.applied_adjustments.brightness - 0.82).abs() < f32::EPSILON);
        assert_eq!(restored.applied_adjustments.temperature, 4200);
        assert_hardware_ramp(&engine, &display, &warm());
    }

    #[test]
    fn confirming_color_clears_bypass_and_writes_hardware() {
        let _guard = lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        engine.set_bypass(true).unwrap();
        assert!(engine.snapshot().bypass);
        let display = engine.snapshot().backend.displays[0].id.clone();
        let applied = engine.confirm_color(warm(), display.clone()).unwrap();
        assert!(!applied.bypass);
        assert!(!applied.config.settings.bypass);
        assert_hardware_ramp(&engine, &display, &warm());
    }

    #[test]
    fn applying_profile_clears_bypass_and_writes_hardware() {
        let _guard = lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        engine.set_bypass(true).unwrap();
        let display = engine.snapshot().backend.displays[0].id.clone();
        let applied = engine.apply_profile("night").unwrap();
        assert!(!applied.bypass);
        let night = applied
            .config
            .profile_by_id("night")
            .unwrap()
            .adjustments
            .clone();
        assert_hardware_ramp(&engine, &display, &night);
    }

    #[test]
    fn preview_writes_hardware_and_end_preview_restores_committed_color() {
        let _guard = lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        let display = engine.snapshot().backend.displays[0].id.clone();
        engine.confirm_color(warm(), display.clone()).unwrap();
        let preview = ColorAdjustments {
            brightness: 0.7,
            ..ColorAdjustments::default()
        };
        engine
            .preview_adjustments(preview.clone(), display.clone())
            .unwrap();
        assert_hardware_ramp(&engine, &display, &preview);
        engine.end_preview().unwrap();
        assert_hardware_ramp(&engine, &display, &warm());
    }

    #[test]
    fn enabled_schedule_never_overrides_saved_color() {
        let _guard = lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let path = config_file_path(dir.path());
        let mut config = AppConfig::default();
        config.schedule.enabled = true;
        config.schedule.night_start = "00:00".into();
        config.schedule.night_end = "23:59".into();
        save_to_path(&path, &config).unwrap();
        let (engine, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        let display = engine.snapshot().backend.displays[0].id.clone();
        engine.confirm_color(warm(), display.clone()).unwrap();
        assert!(engine.tick_schedule().unwrap().is_none());
        let state = engine.snapshot();
        assert!(state.config.schedule.enabled);
        assert!(state.schedule_period.is_none());
        assert!((state.applied_adjustments.brightness - 0.82).abs() < f32::EPSILON);
        assert_eq!(state.applied_adjustments.temperature, 4200);
        assert_hardware_ramp(&engine, &display, &warm());
    }

    #[test]
    fn custom_profile_can_be_bound_to_a_hotkey_and_activated_by_id() {
        let _guard = lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        let mut config = engine.snapshot().config;
        let created = crate::profiles::create_custom_profile(
            "Studio",
            ColorAdjustments {
                temperature: 5400,
                brightness: 0.9,
                ..ColorAdjustments::default()
            },
        );
        let id = created.id.clone();
        config.profiles.push(created);
        config.hotkeys.push(crate::models::HotkeyBinding {
            id: "hk-custom".into(),
            accelerator: "Ctrl+Alt+5".into(),
            action: crate::models::HotkeyAction::ActivateProfile {
                profile_id: id.clone(),
            },
            enabled: true,
        });
        engine.save_config(config).unwrap();

        let state = engine.apply_profile(&id).unwrap();
        assert_eq!(state.active_profile_id, id);
        assert_eq!(state.applied_adjustments.temperature, 5400);
        assert!((state.applied_adjustments.brightness - 0.9).abs() < f32::EPSILON);
        assert!(state.config.hotkeys.iter().any(|binding| matches!(
            &binding.action,
            crate::models::HotkeyAction::ActivateProfile { profile_id } if profile_id == &id
        )));
    }

    #[test]
    fn custom_profile_color_updates_only_that_profile_and_persists() {
        let _guard = lock_engine_tests();
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        let display = engine.snapshot().backend.displays[0].id.clone();
        let base_before = engine
            .config()
            .profile_by_id("night")
            .unwrap()
            .adjustments
            .clone();
        let created = crate::profiles::create_custom_profile("Studio", ColorAdjustments::default());
        let id = created.id.clone();
        let mut config = engine.config();
        config.profiles.push(created);
        engine.save_config(config).unwrap();
        engine.apply_profile(&id).unwrap();

        let updated = ColorAdjustments {
            brightness: 0.78,
            temperature: 5200,
            vibrance: 24.0,
            ..ColorAdjustments::default()
        };
        let expected = updated.clone().clamped();
        let state = engine
            .confirm_profile_color(&id, updated, display.clone())
            .unwrap();
        assert_eq!(state.active_profile_id, id);
        assert_eq!(state.applied_adjustments, expected);
        let saved = engine.config();
        assert_eq!(saved.profile_by_id(&id).unwrap().adjustments, expected);
        assert_eq!(
            saved.profile_by_id("night").unwrap().adjustments,
            base_before
        );
        assert!(engine
            .confirm_profile_color("night", ColorAdjustments::default(), display)
            .is_err());

        let (reloaded, _rx) = Engine::initialize_in(dir.path().to_path_buf()).unwrap();
        assert_eq!(
            reloaded.config().profile_by_id(&id).unwrap().adjustments,
            expected
        );
        assert_eq!(
            reloaded
                .config()
                .profile_by_id("night")
                .unwrap()
                .adjustments,
            base_before
        );
    }
}
