use super::{GammaController, ProcessMonitor, VibranceController};
use crate::displays::resolve_connected_target;
use crate::lut::identity_ramp;
use crate::models::{DisplayInfo, ForegroundApp, GammaRamp, GpuBackendStatus, ProcessInfo};
use std::collections::HashMap;
use std::sync::mpsc::Sender;

pub fn create_gamma_controller() -> Box<dyn GammaController> {
    Box::new(StubGamma::new())
}

pub fn create_vibrance_controller() -> Box<dyn VibranceController> {
    Box::new(StubVibrance)
}

pub fn create_process_monitor() -> Box<dyn ProcessMonitor> {
    Box::new(StubProcessMonitor)
}

struct StubGamma {
    original: Option<GammaRamp>,
    current: HashMap<String, GammaRamp>,
    displays: Vec<DisplayInfo>,
    target_id: String,
}

impl StubGamma {
    fn new() -> Self {
        let displays = stub_displays();
        let target_id = resolve_connected_target(&displays, "");
        Self {
            original: None,
            current: HashMap::new(),
            displays,
            target_id,
        }
    }
}

fn stub_displays() -> Vec<DisplayInfo> {
    vec![
        DisplayInfo::stub(
            r"\\.\DISPLAY1",
            "Mock display (non-Windows stub)",
            true,
            0,
            0,
            1920,
            1080,
        ),
        DisplayInfo::stub(
            r"\\.\DISPLAY2",
            "Mock display 2",
            false,
            1920,
            0,
            2560,
            1440,
        ),
    ]
}

impl GammaController for StubGamma {
    fn capture_original(&mut self) -> Result<(), String> {
        self.original = Some(identity_ramp());
        self.current.clear();
        for display in &self.displays {
            self.current.insert(display.id.clone(), identity_ramp());
        }
        Ok(())
    }

    fn apply_ramp(&mut self, ramp: &GammaRamp) -> Result<(), String> {
        self.target_id = resolve_connected_target(&self.displays, &self.target_id);
        if self.target_id.is_empty() {
            return Err("No active displays were enumerated.".into());
        }
        self.current.insert(self.target_id.clone(), *ramp);
        Ok(())
    }

    fn apply_ramp_to(&mut self, display_id: &str, ramp: &GammaRamp) -> Result<(), String> {
        let Some(display) = self
            .displays
            .iter()
            .find(|item| item.id == display_id || item.device_name == display_id)
        else {
            return Err(format!("Display {display_id} is not connected."));
        };
        self.current.insert(display.id.clone(), *ramp);
        Ok(())
    }

    fn restore(&mut self) -> Result<(), String> {
        let ramp = self.original.unwrap_or_else(identity_ramp);
        for display in &self.displays {
            self.current.insert(display.id.clone(), ramp);
        }
        Ok(())
    }

    fn restore_display(&mut self, display_id: &str) -> Result<(), String> {
        let ramp = self.original.unwrap_or_else(identity_ramp);
        if let Some(display) = self
            .displays
            .iter()
            .find(|item| item.id == display_id || item.device_name == display_id)
        {
            self.current.insert(display.id.clone(), ramp);
        }
        Ok(())
    }

    fn set_target_display(&mut self, display_id: &str) -> Result<(), String> {
        self.target_id = resolve_connected_target(&self.displays, display_id);
        Ok(())
    }

    fn target_display(&self) -> String {
        resolve_connected_target(&self.displays, &self.target_id)
    }

    fn displays(&self) -> Vec<DisplayInfo> {
        self.displays.clone()
    }

    fn available(&self) -> bool {
        false
    }

    fn detail(&self) -> String {
        "Gamma ramp control is available on Windows via SetDeviceGammaRamp. This build is using the development stub.".into()
    }

    fn current_ramp(&self, display_id: &str) -> Option<GammaRamp> {
        self.displays
            .iter()
            .find(|item| item.id == display_id || item.device_name == display_id)
            .and_then(|display| self.current.get(&display.id).copied())
    }
}

struct StubVibrance;

impl VibranceController for StubVibrance {
    fn capture_original(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn apply_vibrance(&mut self, _percent: f32) -> Result<(), String> {
        Ok(())
    }

    fn restore(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn statuses(&self) -> Vec<GpuBackendStatus> {
        vec![
            GpuBackendStatus {
                vendor: "NVIDIA".into(),
                available: false,
                library: "nvapi64.dll".into(),
                detail: "NVAPI is loaded dynamically on Windows. Unavailable in this environment."
                    .into(),
            },
            GpuBackendStatus {
                vendor: "AMD ADL".into(),
                available: false,
                library: "atiadlxx.dll".into(),
                detail:
                    "AMD ADL is loaded dynamically on Windows. Unavailable in this environment."
                        .into(),
            },
            GpuBackendStatus {
                vendor: "AMD ADLX".into(),
                available: false,
                library: "amdadlx64.dll".into(),
                detail: "AMD ADLX is probed on Windows. Unavailable in this environment.".into(),
            },
        ]
    }
}

struct StubProcessMonitor;

impl ProcessMonitor for StubProcessMonitor {
    fn list_processes(&self) -> Vec<ProcessInfo> {
        vec![
            ProcessInfo {
                pid: 1001,
                name: "cs2.exe".into(),
                path: r"C:\Games\cs2.exe".into(),
                title: "Counter-Strike 2".into(),
            },
            ProcessInfo {
                pid: 1002,
                name: "Code.exe".into(),
                path: r"C:\Users\demo\AppData\Local\Programs\Microsoft VS Code\Code.exe".into(),
                title: "Visual Studio Code".into(),
            },
            ProcessInfo {
                pid: 1003,
                name: "VALORANT-Win64-Shipping.exe".into(),
                path: r"C:\Riot Games\VALORANT\live\VALORANT-Win64-Shipping.exe".into(),
                title: "VALORANT".into(),
            },
        ]
    }

    fn current_foreground(&self) -> Option<ForegroundApp> {
        Some(ForegroundApp {
            pid: 1002,
            name: "Code.exe".into(),
            path: r"C:\Users\demo\AppData\Local\Programs\Microsoft VS Code\Code.exe".into(),
        })
    }

    fn start_watching(&mut self, _tx: Sender<ForegroundApp>) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lut::build_gamma_ramp;
    use crate::models::ColorAdjustments;

    #[test]
    fn stub_applies_ramp_only_to_the_selected_display() {
        let mut gamma = StubGamma::new();
        gamma.capture_original().unwrap();
        gamma.set_target_display(r"\\.\DISPLAY2").unwrap();
        let ramp = build_gamma_ramp(&ColorAdjustments {
            brightness: 0.7,
            ..ColorAdjustments::default()
        });
        gamma.apply_ramp(&ramp).unwrap();
        assert_eq!(gamma.current.get(r"\\.\DISPLAY2").copied(), Some(ramp));
        assert_eq!(
            gamma.current.get(r"\\.\DISPLAY1").copied(),
            Some(identity_ramp())
        );
    }

    #[test]
    fn switching_target_keeps_the_previous_display_ramp() {
        let mut gamma = StubGamma::new();
        gamma.capture_original().unwrap();
        let ramp = build_gamma_ramp(&ColorAdjustments {
            temperature: 4000,
            ..ColorAdjustments::default()
        });
        gamma.apply_ramp(&ramp).unwrap();
        gamma.set_target_display(r"\\.\DISPLAY2").unwrap();
        assert_eq!(gamma.current.get(r"\\.\DISPLAY1").copied(), Some(ramp));
        assert_eq!(gamma.target_display(), r"\\.\DISPLAY2");
    }

    #[test]
    fn apply_ramp_to_writes_only_the_named_display() {
        let mut gamma = StubGamma::new();
        gamma.capture_original().unwrap();
        let ramp = build_gamma_ramp(&ColorAdjustments {
            gain_b: 0.7,
            ..ColorAdjustments::default()
        });
        gamma.apply_ramp_to(r"\\.\DISPLAY2", &ramp).unwrap();
        assert_eq!(gamma.current.get(r"\\.\DISPLAY2").copied(), Some(ramp));
        assert_eq!(
            gamma.current.get(r"\\.\DISPLAY1").copied(),
            Some(identity_ramp())
        );
    }
}
