use crate::config::{config_file_path, load_or_default, save_to_path};
use crate::lut::build_gamma_ramp;
use crate::matching::match_profile_id;
use crate::models::{AppConfig, ColorAdjustments, ForegroundApp, RuntimeState};
use crate::platform::{
    backend_status, create_gamma_controller, create_process_monitor, create_vibrance_controller,
    GammaController, ProcessMonitor, VibranceController,
};
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

pub struct EngineInner {
    pub config_path: PathBuf,
    pub config: AppConfig,
    pub active_profile_id: String,
    pub auto_switch: bool,
    pub foreground: Option<ForegroundApp>,
    pub last_error: Option<String>,
    pub gamma: Box<dyn GammaController>,
    pub vibrance: Box<dyn VibranceController>,
    pub processes: Box<dyn ProcessMonitor>,
    pub previewing: bool,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Mutex<EngineInner>>,
}

impl Engine {
    pub fn initialize(app: &AppHandle) -> Result<(Self, Receiver<ForegroundApp>), String> {
        let config_dir = app
            .path()
            .app_config_dir()
            .map_err(|e| format!("unable to resolve config directory: {e}"))?;
        std::fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;
        let config_path = config_file_path(&config_dir);
        let config = load_or_default(&config_dir);

        let mut gamma = create_gamma_controller();
        let mut vibrance = create_vibrance_controller();
        let mut processes = create_process_monitor();

        let _ = gamma.capture_original();
        let _ = vibrance.capture_original();

        let (tx, rx) = mpsc::channel();
        let _ = processes.start_watching(tx);

        let default_id = config.settings.default_profile_id.clone();
        let auto_switch = config.settings.auto_switch;
        let engine = Self {
            inner: Arc::new(Mutex::new(EngineInner {
                config_path,
                config,
                active_profile_id: default_id,
                auto_switch,
                foreground: processes.current_foreground(),
                last_error: None,
                gamma,
                vibrance,
                processes,
                previewing: false,
            })),
        };

        engine.apply_startup_profile()?;
        Ok((engine, rx))
    }

    fn apply_startup_profile(&self) -> Result<(), String> {
        let mut inner = self.inner.lock();
        if inner.auto_switch {
            if let Some(fg) = inner.foreground.clone() {
                let profile_id = match_profile_id(
                    &fg.path,
                    &inner.config.app_rules,
                    &inner.config.settings.default_profile_id,
                )
                .to_string();
                return apply_profile_locked(&mut inner, &profile_id);
            }
        }
        let default_id = inner.config.settings.default_profile_id.clone();
        apply_profile_locked(&mut inner, &default_id)
    }

    pub fn snapshot(&self) -> RuntimeState {
        let inner = self.inner.lock();
        RuntimeState {
            config: inner.config.clone(),
            active_profile_id: inner.active_profile_id.clone(),
            auto_switch: inner.auto_switch,
            foreground: inner.foreground.clone(),
            backend: backend_status(inner.gamma.as_ref(), inner.vibrance.as_ref()),
            last_error: inner.last_error.clone(),
        }
    }

    pub fn save_config(&self, config: AppConfig) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.config = config.sanitize();
        inner.auto_switch = inner.config.settings.auto_switch;
        save_to_path(&inner.config_path, &inner.config).map_err(|e| e.to_string())?;
        if !inner.previewing {
            if inner.auto_switch {
                apply_for_foreground_locked(&mut inner)?;
            } else if inner
                .config
                .profile_by_id(&inner.active_profile_id)
                .is_none()
            {
                let default_id = inner.config.settings.default_profile_id.clone();
                apply_profile_locked(&mut inner, &default_id)?;
            } else {
                let id = inner.active_profile_id.clone();
                apply_profile_locked(&mut inner, &id)?;
            }
        }
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn apply_profile(&self, profile_id: &str) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        apply_profile_locked(&mut inner, profile_id)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn preview_adjustments(
        &self,
        adjustments: ColorAdjustments,
    ) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = true;
        apply_adjustments_locked(&mut inner, &adjustments)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn end_preview(&self) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        let id = inner.active_profile_id.clone();
        apply_profile_locked(&mut inner, &id)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn reset_default(&self) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.previewing = false;
        let default_id = inner.config.settings.default_profile_id.clone();
        apply_profile_locked(&mut inner, &default_id)?;
        drop(inner);
        Ok(self.snapshot())
    }

    pub fn set_auto_switch(&self, enabled: bool) -> Result<RuntimeState, String> {
        let mut inner = self.inner.lock();
        inner.auto_switch = enabled;
        inner.config.settings.auto_switch = enabled;
        save_to_path(&inner.config_path, &inner.config).map_err(|e| e.to_string())?;
        if enabled {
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
        if inner.previewing || !inner.auto_switch {
            drop(inner);
            return Ok(Some(self.snapshot()));
        }
        apply_for_foreground_locked(&mut inner)?;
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

    pub fn emit_state(&self, app: &AppHandle) {
        let _ = app.emit("chromashift://state", self.snapshot());
    }

    pub fn config(&self) -> AppConfig {
        self.inner.lock().config.clone()
    }
}

fn apply_for_foreground_locked(inner: &mut EngineInner) -> Result<(), String> {
    let path = inner
        .foreground
        .as_ref()
        .map(|fg| fg.path.clone())
        .unwrap_or_default();
    let profile_id = match_profile_id(
        &path,
        &inner.config.app_rules,
        &inner.config.settings.default_profile_id,
    )
    .to_string();
    apply_profile_locked(inner, &profile_id)
}

fn apply_profile_locked(inner: &mut EngineInner, profile_id: &str) -> Result<(), String> {
    let profile = inner
        .config
        .profile_by_id(profile_id)
        .cloned()
        .unwrap_or_else(|| inner.config.default_profile());
    inner.active_profile_id = profile.id.clone();
    apply_adjustments_locked(inner, &profile.adjustments)
}

fn apply_adjustments_locked(
    inner: &mut EngineInner,
    adjustments: &ColorAdjustments,
) -> Result<(), String> {
    let ramp = build_gamma_ramp(adjustments);
    let mut errors = Vec::new();
    if let Err(err) = inner.gamma.apply_ramp(&ramp) {
        errors.push(err);
    }
    if let Err(err) = inner.vibrance.apply_vibrance(adjustments.vibrance) {
        errors.push(err);
    }
    if errors.is_empty() {
        inner.last_error = None;
        Ok(())
    } else {
        let message = errors.join("; ");
        inner.last_error = Some(message.clone());
        // Stubs and missing GPU libraries should not fail the UI path.
        if inner.gamma.available() {
            Err(message)
        } else {
            Ok(())
        }
    }
}
