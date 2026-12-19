use super::{GammaController, ProcessMonitor, VibranceController};
use crate::lut::identity_ramp;
use crate::models::{DisplayInfo, ForegroundApp, GammaRamp, GpuBackendStatus, ProcessInfo};
use std::sync::mpsc::Sender;

pub fn create_gamma_controller() -> Box<dyn GammaController> {
    Box::new(StubGamma::default())
}

pub fn create_vibrance_controller() -> Box<dyn VibranceController> {
    Box::new(StubVibrance)
}

pub fn create_process_monitor() -> Box<dyn ProcessMonitor> {
    Box::new(StubProcessMonitor)
}

#[derive(Default)]
struct StubGamma {
    original: Option<GammaRamp>,
    current: Option<GammaRamp>,
}

impl GammaController for StubGamma {
    fn capture_original(&mut self) -> Result<(), String> {
        self.original = Some(identity_ramp());
        self.current = self.original;
        Ok(())
    }

    fn apply_ramp(&mut self, ramp: &GammaRamp) -> Result<(), String> {
        self.current = Some(*ramp);
        Ok(())
    }

    fn restore(&mut self) -> Result<(), String> {
        self.current = self.original;
        Ok(())
    }

    fn displays(&self) -> Vec<DisplayInfo> {
        vec![DisplayInfo {
            id: "stub-primary".into(),
            name: "Mock display (non-Windows stub)".into(),
            primary: true,
        }]
    }

    fn available(&self) -> bool {
        false
    }

    fn detail(&self) -> String {
        "Gamma ramp control is available on Windows via SetDeviceGammaRamp. This build is using the development stub.".into()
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
