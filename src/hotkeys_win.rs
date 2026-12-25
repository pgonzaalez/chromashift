//! Windows low-level keyboard and mouse hook.
//!
//! `RegisterHotKey` cannot bind mouse buttons and rejects several keys, so the
//! app observes keyboard and mouse input globally through `WH_KEYBOARD_LL` and
//! `WH_MOUSE_LL` instead. The hook thread only matches against a shared table
//! and forwards events over channels; all app work stays on the UI thread.

use crate::hotkeys::{
    key_name_to_vk, mouse_button_code, mouse_button_name, parse_accelerator, vk_to_key_name,
    HotkeyCaptureEvent, HotkeyModifiers,
};
use crate::models::{HotkeyAction, HotkeyBinding};
use parking_lot::Mutex;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::OnceLock;
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WM_XBUTTONDOWN, XBUTTON1,
};

const VK_ESCAPE: u32 = 0x1B;

#[derive(Debug, Clone, PartialEq, Eq)]
enum HookKey {
    Keyboard(u32),
    Mouse(u32),
}

#[derive(Debug, Clone)]
struct CompiledBinding {
    modifiers: HotkeyModifiers,
    key: HookKey,
    action: HotkeyAction,
}

#[derive(Default)]
struct HookShared {
    bindings: Vec<CompiledBinding>,
    capture: bool,
    pressed_keys: HashSet<u32>,
    action_tx: Option<Sender<HotkeyAction>>,
    capture_tx: Option<Sender<HotkeyCaptureEvent>>,
}

static SHARED: OnceLock<Mutex<HookShared>> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);

fn shared() -> &'static Mutex<HookShared> {
    SHARED.get_or_init(|| Mutex::new(HookShared::default()))
}

pub struct InputHook {
    action_rx: Receiver<HotkeyAction>,
    capture_rx: Receiver<HotkeyCaptureEvent>,
}

impl InputHook {
    pub fn new() -> Self {
        let (action_tx, action_rx) = mpsc::channel();
        let (capture_tx, capture_rx) = mpsc::channel();
        {
            let mut state = shared().lock();
            state.bindings.clear();
            state.capture = false;
            state.pressed_keys.clear();
            state.action_tx = Some(action_tx);
            state.capture_tx = Some(capture_tx);
        }
        if !STARTED.swap(true, Ordering::SeqCst) {
            let _ = std::thread::Builder::new()
                .name("chromashift-input-hook".into())
                .spawn(run_hook_thread);
        }
        Self {
            action_rx,
            capture_rx,
        }
    }

    pub fn set_bindings(&self, bindings: &[HotkeyBinding]) -> Result<(), String> {
        let mut compiled = Vec::new();
        let mut first_error = None;
        for binding in bindings {
            if !binding.enabled || binding.accelerator.trim().is_empty() {
                continue;
            }
            let parsed =
                parse_accelerator(&binding.accelerator).and_then(|(modifiers, key_name)| {
                    let key = if let Some(code) = mouse_button_code(&key_name) {
                        Some(HookKey::Mouse(code))
                    } else {
                        key_name_to_vk(&key_name).map(HookKey::Keyboard)
                    };
                    key.map(|key| (modifiers, key))
                });
            match parsed {
                Some((modifiers, key)) => compiled.push(CompiledBinding {
                    modifiers,
                    key,
                    action: binding.action.clone(),
                }),
                None => {
                    let message = format!("unsupported hotkey '{}'", binding.accelerator);
                    crate::crashlog::log_error(&message);
                    first_error.get_or_insert(message);
                }
            }
        }
        let mut state = shared().lock();
        state.bindings = compiled;
        match first_error {
            Some(message) => Err(message),
            None => Ok(()),
        }
    }

    pub fn begin_capture(&self) {
        while self.capture_rx.try_recv().is_ok() {}
        let mut state = shared().lock();
        state.capture = true;
    }

    pub fn end_capture(&self) {
        let mut state = shared().lock();
        state.capture = false;
        drop(state);
        while self.capture_rx.try_recv().is_ok() {}
    }

    pub fn take_capture(&self) -> Option<HotkeyCaptureEvent> {
        let event = self.capture_rx.try_recv().ok()?;
        {
            let mut state = shared().lock();
            state.capture = false;
        }
        Some(event)
    }

    pub fn try_recv_action(&self) -> Option<HotkeyAction> {
        self.action_rx.try_recv().ok()
    }

    pub fn discard_pending(&self) {
        while self.action_rx.try_recv().is_ok() {}
    }
}

impl Default for InputHook {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for InputHook {
    fn drop(&mut self) {
        let mut state = shared().lock();
        state.bindings.clear();
        state.capture = false;
        state.action_tx = None;
        state.capture_tx = None;
    }
}

fn current_modifiers() -> HotkeyModifiers {
    let down = |vk: i32| unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 };
    HotkeyModifiers {
        control: down(0x11) || down(0xA2) || down(0xA3),
        alt: down(0x12) || down(0xA4) || down(0xA5),
        shift: down(0x10) || down(0xA0) || down(0xA1),
        platform: down(0x5B) || down(0x5C),
    }
}

fn is_modifier_vk(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

fn dispatch_key_down(vk: u32) {
    if is_modifier_vk(vk) {
        return;
    }
    let mut state = shared().lock();
    if !state.pressed_keys.insert(vk) {
        return;
    }
    let modifiers = current_modifiers();
    if state.capture {
        let event = if vk == VK_ESCAPE {
            HotkeyCaptureEvent::Cancel
        } else {
            HotkeyCaptureEvent::Key {
                modifiers,
                key: vk_to_key_name(vk),
            }
        };
        state.capture = false;
        if let Some(tx) = &state.capture_tx {
            let _ = tx.send(event);
        }
        return;
    }
    let action = state
        .bindings
        .iter()
        .find(|binding| binding.modifiers == modifiers && binding.key == HookKey::Keyboard(vk))
        .map(|binding| binding.action.clone());
    if let (Some(action), Some(tx)) = (action, state.action_tx.as_ref()) {
        let _ = tx.send(action);
    }
}

fn dispatch_mouse_down(code: u32) {
    let mut state = shared().lock();
    let modifiers = current_modifiers();
    if state.capture {
        state.capture = false;
        if let Some(tx) = &state.capture_tx {
            if let Some(key) = mouse_button_name(code) {
                let _ = tx.send(HotkeyCaptureEvent::Key {
                    modifiers,
                    key: key.to_string(),
                });
            }
        }
        return;
    }
    let action = state
        .bindings
        .iter()
        .find(|binding| binding.modifiers == modifiers && binding.key == HookKey::Mouse(code))
        .map(|binding| binding.action.clone());
    if let (Some(action), Some(tx)) = (action, state.action_tx.as_ref()) {
        let _ = tx.send(action);
    }
}

fn run_hook_thread() {
    unsafe {
        let module = GetModuleHandleW(None)
            .ok()
            .map(|handle| HINSTANCE(handle.0));
        let _keyboard_hook = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0)
        {
            Ok(hook) => Some(hook),
            Err(err) => {
                crate::crashlog::log_error(&format!(
                    "SetWindowsHookExW(WH_KEYBOARD_LL) failed: {err}"
                ));
                None
            }
        };
        let _mouse_hook = match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module, 0) {
            Ok(hook) => Some(hook),
            Err(err) => {
                crate::crashlog::log_error(&format!(
                    "SetWindowsHookExW(WH_MOUSE_LL) failed: {err}"
                ));
                None
            }
        };
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        if let Some(hook) = _keyboard_hook {
            let _ = UnhookWindowsHookEx(hook);
        }
        if let Some(hook) = _mouse_hook {
            let _ = UnhookWindowsHookEx(hook);
        }
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let message = wparam.0 as u32;
        let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let vk = info.vkCode;
        if message == WM_KEYDOWN || message == WM_SYSKEYDOWN {
            dispatch_key_down(vk);
        } else if message == WM_KEYUP || message == WM_SYSKEYUP {
            shared().lock().pressed_keys.remove(&vk);
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let message = wparam.0 as u32;
        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        let button = match message {
            WM_LBUTTONDOWN => Some(1),
            WM_RBUTTONDOWN => Some(2),
            WM_MBUTTONDOWN => Some(3),
            WM_XBUTTONDOWN => {
                let xbutton = ((info.mouseData >> 16) & 0xFFFF) as u16;
                Some(if xbutton == XBUTTON1 { 4 } else { 5 })
            }
            _ => None,
        };
        if let Some(button) = button {
            dispatch_mouse_down(button);
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}
