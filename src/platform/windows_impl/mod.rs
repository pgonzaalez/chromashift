mod amd;
mod gamma;
mod nvidia;
mod processes;

use super::{GammaController, ProcessMonitor, VibranceController};
use crate::models::GpuBackendStatus;

pub fn create_gamma_controller() -> Box<dyn GammaController> {
    Box::new(gamma::WindowsGammaController::new())
}

pub fn create_vibrance_controller() -> Box<dyn VibranceController> {
    Box::new(CompositeVibrance::new())
}

pub fn create_process_monitor() -> Box<dyn ProcessMonitor> {
    Box::new(processes::WindowsProcessMonitor::new())
}

struct CompositeVibrance {
    nvidia: nvidia::NvidiaVibrance,
    amd_adl: amd::AmdAdlVibrance,
    adlx_detected: bool,
}

impl CompositeVibrance {
    fn new() -> Self {
        Self {
            nvidia: nvidia::NvidiaVibrance::load(),
            amd_adl: amd::AmdAdlVibrance::load(),
            adlx_detected: amd::probe_adlx(),
        }
    }
}

impl VibranceController for CompositeVibrance {
    fn capture_original(&mut self) -> Result<(), String> {
        let mut errors = Vec::new();
        if let Err(err) = self.nvidia.capture_original() {
            errors.push(err);
        }
        if let Err(err) = self.amd_adl.capture_original() {
            errors.push(err);
        }
        if errors.len() == 2 && !self.nvidia.available() && !self.amd_adl.available() {
            Ok(())
        } else if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    fn apply_vibrance(&mut self, percent: f32) -> Result<(), String> {
        let mut applied = false;
        let mut errors = Vec::new();
        if self.nvidia.available() {
            match self.nvidia.apply_vibrance(percent) {
                Ok(()) => applied = true,
                Err(err) => errors.push(err),
            }
        }
        if self.amd_adl.available() {
            match self.amd_adl.apply_vibrance(percent) {
                Ok(()) => applied = true,
                Err(err) => errors.push(err),
            }
        }
        if applied || (!self.nvidia.available() && !self.amd_adl.available()) {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    fn restore(&mut self) -> Result<(), String> {
        let _ = self.nvidia.restore();
        let _ = self.amd_adl.restore();
        Ok(())
    }

    fn statuses(&self) -> Vec<GpuBackendStatus> {
        vec![
            self.nvidia.status(),
            self.amd_adl.status(),
            GpuBackendStatus {
                vendor: "AMD ADLX".into(),
                available: self.adlx_detected,
                library: "amdadlx64.dll".into(),
                detail: if self.adlx_detected {
                    if self.amd_adl.available() {
                        "ADLX runtime detected. Saturation is applied through the ADL compatibility path.".into()
                    } else {
                        "ADLX runtime detected, but ADL saturation APIs are unavailable on this driver.".into()
                    }
                } else {
                    "amdadlx64.dll was not found.".into()
                },
            },
        ]
    }
}
