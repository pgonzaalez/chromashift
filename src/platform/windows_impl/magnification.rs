use crate::crashlog::log_error;
use crate::mag_effect::{
    adjustments_to_matrix, hue_rotation_matrix, identity_matrix, MagColorMatrix,
};
use crate::models::ColorAdjustments;
use libloading::Library;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::Win32::Foundation::GetLastError;

type MagInit = unsafe extern "system" fn() -> i32;
type MagUninit = unsafe extern "system" fn() -> i32;
type MagSetFullscreen = unsafe extern "system" fn(*mut MagColorEffect) -> i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct MagColorEffect {
    transform: MagColorMatrix,
}

struct MagRuntime {
    _library: Library,
    uninitialize: Option<MagUninit>,
    set_fullscreen: MagSetFullscreen,
    available: bool,
    detail: String,
}

static RUNTIME: Mutex<Option<MagRuntime>> = Mutex::new(None);
static REFS: AtomicUsize = AtomicUsize::new(0);

/// Process-wide Magnification API handle.
///
/// `MagInitialize` / `MagUninitialize` are global. Unit tests construct several
/// engines at once, so the runtime is refcounted and guarded by a mutex.
pub struct MagnificationBackend {
    detail: String,
}

impl MagnificationBackend {
    pub fn acquire() -> Self {
        REFS.fetch_add(1, Ordering::SeqCst);
        Self {
            detail: "Magnification API is loaded on demand.".into(),
        }
    }

    pub fn available(&self) -> bool {
        with_runtime(|runtime| runtime.available).unwrap_or(false)
    }

    pub fn detail(&self) -> String {
        with_runtime(|runtime| runtime.detail.clone()).unwrap_or_else(|_| self.detail.clone())
    }

    pub fn apply_adjustments(&mut self, adjustments: &ColorAdjustments) -> Result<(), String> {
        set_matrix(&adjustments_to_matrix(adjustments))
    }

    /// Apply only a hue rotation. Used alongside the gamma ramp on SDR
    /// desktops, where per-channel LUTs cannot mix color channels.
    pub fn apply_hue(&mut self, degrees: f32) -> Result<(), String> {
        set_matrix(&hue_rotation_matrix(degrees))
    }

    pub fn reset_identity(&mut self) -> Result<(), String> {
        if RUNTIME.lock().is_none() {
            return Ok(());
        }
        set_matrix(&identity_matrix())
    }
}

impl Drop for MagnificationBackend {
    fn drop(&mut self) {
        if REFS.fetch_sub(1, Ordering::SeqCst) == 1 {
            shutdown_runtime();
        }
    }
}

fn with_runtime<T>(f: impl FnOnce(&MagRuntime) -> T) -> Result<T, String> {
    let mut slot = RUNTIME.lock();
    if slot.is_none() {
        *slot = Some(load_runtime()?);
    }
    Ok(f(slot.as_ref().expect("magnification runtime")))
}

fn load_runtime() -> Result<MagRuntime, String> {
    unsafe {
        let library = Library::new("Magnification.dll")
            .map_err(|e| format!("Magnification.dll not loaded: {e}"))?;
        let initialize = *library
            .get::<MagInit>(b"MagInitialize")
            .map_err(|e| format!("MagInitialize missing: {e}"))?;
        let uninitialize = library
            .get::<MagUninit>(b"MagUninitialize")
            .ok()
            .map(|symbol| *symbol);
        let set_fullscreen = *library
            .get::<MagSetFullscreen>(b"MagSetFullscreenColorEffect")
            .map_err(|e| format!("MagSetFullscreenColorEffect missing: {e}"))?;
        let ok = initialize();
        if ok == 0 {
            let err = GetLastError();
            return Err(format!("MagInitialize failed (GetLastError={})", err.0));
        }
        Ok(MagRuntime {
            _library: library,
            uninitialize,
            set_fullscreen,
            available: true,
            detail: "Magnification API fullscreen color effect is ready.".into(),
        })
    }
}

fn set_matrix(matrix: &MagColorMatrix) -> Result<(), String> {
    let mut slot = RUNTIME.lock();
    if slot.is_none() {
        *slot = Some(load_runtime()?);
    }
    let runtime = slot.as_mut().expect("magnification runtime");
    if !runtime.available {
        return Err(runtime.detail.clone());
    }
    let mut effect = MagColorEffect { transform: *matrix };
    let ok = unsafe { (runtime.set_fullscreen)(&mut effect) };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        let message = format!(
            "MagSetFullscreenColorEffect failed (GetLastError={})",
            err.0
        );
        log_error(&message);
        Err(message)
    } else {
        Ok(())
    }
}

fn shutdown_runtime() {
    let mut slot = RUNTIME.lock();
    if let Some(mut runtime) = slot.take() {
        let _ = set_matrix_locked(&mut runtime, &identity_matrix());
        if let Some(uninitialize) = runtime.uninitialize {
            unsafe {
                let _ = uninitialize();
            }
        }
        runtime.available = false;
    }
}

fn set_matrix_locked(runtime: &mut MagRuntime, matrix: &MagColorMatrix) -> Result<(), String> {
    if !runtime.available {
        return Ok(());
    }
    let mut effect = MagColorEffect { transform: *matrix };
    let ok = unsafe { (runtime.set_fullscreen)(&mut effect) };
    if ok == 0 {
        Err("MagSetFullscreenColorEffect failed during shutdown.".into())
    } else {
        Ok(())
    }
}
