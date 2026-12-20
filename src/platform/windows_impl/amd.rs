use crate::models::GpuBackendStatus;
use libloading::Library;
use std::ffi::c_void;

const ADL_OK: i32 = 0;
const ADL_MAX_PATH: usize = 256;
const ADL_DISPLAY_COLOR_SATURATION: i32 = 1 << 2;
const ADL_DISPLAY_DISPLAYINFO_DISPLAYCONNECTED: i32 = 0x1;
const ADL_DISPLAY_DISPLAYINFO_DISPLAYMAPPED: i32 = 0x2;

type AdlMalloc = unsafe extern "C" fn(i32) -> *mut c_void;
type AdlMainControlCreate = unsafe extern "C" fn(AdlMalloc, i32) -> i32;
type AdlMainControlDestroy = unsafe extern "C" fn() -> i32;
type AdlAdapterNumber = unsafe extern "C" fn(*mut i32) -> i32;
type AdlAdapterInfoGet = unsafe extern "C" fn(*mut AdapterInfo, i32) -> i32;
type AdlDisplayInfoGet = unsafe extern "C" fn(i32, *mut i32, *mut *mut AdlDisplayInfo, i32) -> i32;
type AdlDisplayColorGet =
    unsafe extern "C" fn(i32, i32, i32, *mut i32, *mut i32, *mut i32, *mut i32, *mut i32) -> i32;
type AdlDisplayColorSet = unsafe extern "C" fn(i32, i32, i32, i32) -> i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct AdapterInfo {
    size: i32,
    adapter_index: i32,
    udid: [u8; ADL_MAX_PATH],
    bus_number: i32,
    device_number: i32,
    function_number: i32,
    vendor_id: i32,
    adapter_name: [u8; ADL_MAX_PATH],
    display_name: [u8; ADL_MAX_PATH],
    present: i32,
    exist: i32,
    driver_path: [u8; ADL_MAX_PATH],
    driver_path_ext: [u8; ADL_MAX_PATH],
    pnp_string: [u8; ADL_MAX_PATH],
    os_display_index: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AdlDisplayId {
    logical_index: i32,
    physical_index: i32,
    logical_adapter: i32,
    physical_adapter: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AdlDisplayInfo {
    display_id: AdlDisplayId,
    controller_index: i32,
    display_name: [u8; ADL_MAX_PATH],
    manufacturer: [u8; ADL_MAX_PATH],
    display_type: i32,
    output_type: i32,
    connector: i32,
    info_mask: i32,
    info_value: i32,
}

unsafe extern "C" fn adl_malloc(size: i32) -> *mut c_void {
    if size <= 0 {
        return std::ptr::null_mut();
    }
    let layout = std::alloc::Layout::from_size_align(size as usize, 8).unwrap();
    std::alloc::alloc(layout) as *mut c_void
}

pub fn probe_adlx() -> bool {
    unsafe {
        Library::new("amdadlx64.dll")
            .or_else(|_| Library::new("amdadlx32.dll"))
            .is_ok()
    }
}

pub struct AmdAdlVibrance {
    _library: Option<Library>,
    destroy: Option<AdlMainControlDestroy>,
    adapter_info_get: Option<AdlAdapterInfoGet>,
    adapter_number: Option<AdlAdapterNumber>,
    display_info_get: Option<AdlDisplayInfoGet>,
    color_get: Option<AdlDisplayColorGet>,
    color_set: Option<AdlDisplayColorSet>,
    available: bool,
    detail: String,
    originals: Vec<(i32, i32, i32)>,
}

impl AmdAdlVibrance {
    pub fn load() -> Self {
        match unsafe { Self::try_load() } {
            Ok(api) => api,
            Err(detail) => Self {
                _library: None,
                destroy: None,
                adapter_info_get: None,
                adapter_number: None,
                display_info_get: None,
                color_get: None,
                color_set: None,
                available: false,
                detail,
                originals: Vec::new(),
            },
        }
    }

    unsafe fn try_load() -> Result<Self, String> {
        let library = Library::new("atiadlxx.dll")
            .or_else(|_| Library::new("atiadlxy.dll"))
            .map_err(|e| format!("atiadlxx.dll not loaded: {e}"))?;

        let create: libloading::Symbol<AdlMainControlCreate> = library
            .get(b"ADL_Main_Control_Create")
            .map_err(|e| format!("ADL_Main_Control_Create missing: {e}"))?;
        let destroy: libloading::Symbol<AdlMainControlDestroy> = library
            .get(b"ADL_Main_Control_Destroy")
            .map_err(|e| format!("ADL_Main_Control_Destroy missing: {e}"))?;
        let adapter_number: libloading::Symbol<AdlAdapterNumber> = library
            .get(b"ADL_Adapter_NumberOfAdapters_Get")
            .map_err(|e| format!("ADL_Adapter_NumberOfAdapters_Get missing: {e}"))?;
        let adapter_info_get: libloading::Symbol<AdlAdapterInfoGet> = library
            .get(b"ADL_Adapter_AdapterInfo_Get")
            .map_err(|e| format!("ADL_Adapter_AdapterInfo_Get missing: {e}"))?;
        let display_info_get: libloading::Symbol<AdlDisplayInfoGet> = library
            .get(b"ADL_Display_DisplayInfo_Get")
            .map_err(|e| format!("ADL_Display_DisplayInfo_Get missing: {e}"))?;
        let color_get: libloading::Symbol<AdlDisplayColorGet> = library
            .get(b"ADL_Display_Color_Get")
            .map_err(|e| format!("ADL_Display_Color_Get missing: {e}"))?;
        let color_set: libloading::Symbol<AdlDisplayColorSet> = library
            .get(b"ADL_Display_Color_Set")
            .map_err(|e| format!("ADL_Display_Color_Set missing: {e}"))?;

        if create(adl_malloc, 1) != ADL_OK {
            return Err("ADL_Main_Control_Create failed.".into());
        }

        let mut count = 0;
        if adapter_number(&mut count) != ADL_OK || count <= 0 {
            let _ = destroy();
            return Err("ADL reported no adapters.".into());
        }

        Ok(Self {
            destroy: Some(*destroy),
            adapter_info_get: Some(*adapter_info_get),
            adapter_number: Some(*adapter_number),
            display_info_get: Some(*display_info_get),
            color_get: Some(*color_get),
            color_set: Some(*color_set),
            available: true,
            detail: "AMD ADL saturation control is ready.".into(),
            originals: Vec::new(),
            _library: Some(library),
        })
    }

    pub fn available(&self) -> bool {
        self.available
    }

    pub fn status(&self) -> GpuBackendStatus {
        GpuBackendStatus {
            vendor: "AMD ADL".into(),
            available: self.available,
            library: "atiadlxx.dll".into(),
            detail: self.detail.clone(),
        }
    }

    fn connected_displays(&self) -> Vec<(i32, i32)> {
        let (Some(adapter_number), Some(adapter_info_get), Some(display_info_get)) = (
            self.adapter_number,
            self.adapter_info_get,
            self.display_info_get,
        ) else {
            return Vec::new();
        };

        unsafe {
            let mut count = 0;
            if adapter_number(&mut count) != ADL_OK || count <= 0 {
                return Vec::new();
            }
            let mut adapters = vec![
                AdapterInfo {
                    size: std::mem::size_of::<AdapterInfo>() as i32,
                    adapter_index: 0,
                    udid: [0; ADL_MAX_PATH],
                    bus_number: 0,
                    device_number: 0,
                    function_number: 0,
                    vendor_id: 0,
                    adapter_name: [0; ADL_MAX_PATH],
                    display_name: [0; ADL_MAX_PATH],
                    present: 0,
                    exist: 0,
                    driver_path: [0; ADL_MAX_PATH],
                    driver_path_ext: [0; ADL_MAX_PATH],
                    pnp_string: [0; ADL_MAX_PATH],
                    os_display_index: 0,
                };
                count as usize
            ];
            if adapter_info_get(
                adapters.as_mut_ptr(),
                (adapters.len() * std::mem::size_of::<AdapterInfo>()) as i32,
            ) != ADL_OK
            {
                return Vec::new();
            }

            let mut displays = Vec::new();
            for adapter in adapters {
                if adapter.present == 0 {
                    continue;
                }
                let mut num = 0;
                let mut info_ptr: *mut AdlDisplayInfo = std::ptr::null_mut();
                if display_info_get(adapter.adapter_index, &mut num, &mut info_ptr, 0) != ADL_OK
                    || info_ptr.is_null()
                    || num <= 0
                {
                    continue;
                }
                let slice = std::slice::from_raw_parts(info_ptr, num as usize);
                for display in slice {
                    let connected =
                        display.info_value & ADL_DISPLAY_DISPLAYINFO_DISPLAYCONNECTED != 0;
                    let mapped = display.info_value & ADL_DISPLAY_DISPLAYINFO_DISPLAYMAPPED != 0;
                    if connected && mapped {
                        displays.push((adapter.adapter_index, display.display_id.logical_index));
                    }
                }
            }
            displays
        }
    }

    fn read_saturation(&self, adapter: i32, display: i32) -> Result<(i32, i32, i32, i32), String> {
        let get = self
            .color_get
            .ok_or_else(|| "ADL_Display_Color_Get is unavailable".to_string())?;
        let mut current = 0;
        let mut default = 0;
        let mut min = 0;
        let mut max = 0;
        let mut step = 0;
        let status = unsafe {
            get(
                adapter,
                display,
                ADL_DISPLAY_COLOR_SATURATION,
                &mut current,
                &mut default,
                &mut min,
                &mut max,
                &mut step,
            )
        };
        if status == ADL_OK {
            Ok((current, default, min, max))
        } else {
            Err(format!("ADL_Display_Color_Get failed with status {status}"))
        }
    }

    pub fn capture_original(&mut self) -> Result<(), String> {
        if !self.available {
            return Ok(());
        }
        self.originals.clear();
        for (adapter, display) in self.connected_displays() {
            if let Ok((current, _, _, _)) = self.read_saturation(adapter, display) {
                self.originals.push((adapter, display, current));
            }
        }
        Ok(())
    }

    pub fn apply_vibrance(&mut self, percent: f32) -> Result<(), String> {
        if !self.available {
            return Ok(());
        }
        let set = self
            .color_set
            .ok_or_else(|| "ADL_Display_Color_Set is unavailable".to_string())?;
        let mut applied = 0usize;
        for (adapter, display) in self.connected_displays() {
            let (_current, default, min, max) = match self.read_saturation(adapter, display) {
                Ok(values) => values,
                Err(_) => continue,
            };
            let level = map_amd_saturation(percent, default, min, max);
            let status = unsafe { set(adapter, display, ADL_DISPLAY_COLOR_SATURATION, level) };
            if status == ADL_OK {
                applied += 1;
            }
        }
        if applied == 0 {
            Err("ADL saturation was not applied to any connected display.".into())
        } else {
            Ok(())
        }
    }

    pub fn restore(&mut self) -> Result<(), String> {
        if !self.available {
            return Ok(());
        }
        let Some(set) = self.color_set else {
            return Ok(());
        };
        if self.originals.is_empty() {
            return self.apply_vibrance(0.0);
        }
        for (adapter, display, value) in &self.originals {
            unsafe {
                let _ = set(*adapter, *display, ADL_DISPLAY_COLOR_SATURATION, *value);
            }
        }
        Ok(())
    }
}

impl Drop for AmdAdlVibrance {
    fn drop(&mut self) {
        if let Some(destroy) = self.destroy {
            unsafe {
                let _ = destroy();
            }
        }
    }
}

fn map_amd_saturation(percent: f32, default: i32, min: i32, max: i32) -> i32 {
    let pct = percent.clamp(0.0, 100.0) / 100.0;
    if pct <= 0.0 {
        return default.clamp(min, max);
    }
    let start = default.clamp(min, max) as f32;
    (start + (max as f32 - start) * pct).round() as i32
}
