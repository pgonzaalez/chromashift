use crate::matching::executable_name;
use crate::models::{ForegroundApp, ProcessInfo};
use crate::platform::ProcessMonitor;
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;
use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, MAX_PATH};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EnumWindows, GetForegroundWindow, GetMessageW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, TranslateMessage, EVENT_SYSTEM_FOREGROUND, MSG,
    WINEVENT_OUTOFCONTEXT,
};

pub struct WindowsProcessMonitor {
    watching: bool,
}

impl WindowsProcessMonitor {
    pub fn new() -> Self {
        Self { watching: false }
    }
}

impl ProcessMonitor for WindowsProcessMonitor {
    fn list_processes(&self) -> Vec<ProcessInfo> {
        list_running_apps()
    }

    fn current_foreground(&self) -> Option<ForegroundApp> {
        foreground_app()
    }

    fn start_watching(&mut self, tx: Sender<ForegroundApp>) -> Result<(), String> {
        if self.watching {
            return Ok(());
        }
        self.watching = true;

        let hook_tx = tx.clone();
        thread::Builder::new()
            .name("chromashift-winevent".into())
            .spawn(move || unsafe {
                FOREGROUND_TX.with(|slot| {
                    *slot.borrow_mut() = Some(hook_tx);
                });
                let hook = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                if hook.is_invalid() {
                    return;
                }
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).into() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let _ = hook;
            })
            .map_err(|e| format!("failed to start WinEvent thread: {e}"))?;

        thread::Builder::new()
            .name("chromashift-poll".into())
            .spawn(move || {
                let mut last = String::new();
                loop {
                    if let Some(app) = foreground_app() {
                        let key = format!("{}:{}", app.pid, app.path);
                        if key != last {
                            last = key;
                            if tx.send(app).is_err() {
                                break;
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(700));
                }
            })
            .map_err(|e| format!("failed to start foreground poll thread: {e}"))?;

        Ok(())
    }
}

thread_local! {
    static FOREGROUND_TX: std::cell::RefCell<Option<Sender<ForegroundApp>>> = const { std::cell::RefCell::new(None) };
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if let Some(app) = foreground_app() {
        FOREGROUND_TX.with(|slot| {
            if let Some(tx) = slot.borrow().as_ref() {
                let _ = tx.send(app);
            }
        });
    }
}

fn foreground_app() -> Option<ForegroundApp> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        process_from_pid(pid)
    }
}

fn process_from_pid(pid: u32) -> Option<ForegroundApp> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; MAX_PATH as usize];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        if ok.is_err() {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        Some(ForegroundApp {
            pid,
            name: executable_name(&path),
            path,
        })
    }
}

fn list_running_apps() -> Vec<ProcessInfo> {
    let titles = window_titles_by_pid();
    let mut processes = snapshot_processes();
    for process in &mut processes {
        if let Some(title) = titles.get(&process.pid) {
            process.title = title.clone();
        }
    }
    processes.sort_by(|a, b| {
        b.title
            .is_empty()
            .cmp(&a.title.is_empty())
            .then(a.name.cmp(&b.name))
    });
    processes.dedup_by(|a, b| a.path.eq_ignore_ascii_case(&b.path) && !a.path.is_empty());
    processes
}

fn snapshot_processes() -> Vec<ProcessInfo> {
    unsafe {
        let snapshot = match CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            Ok(handle) => handle,
            Err(_) => return Vec::new(),
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut out = Vec::new();
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                if pid != 0 {
                    if let Some(app) = process_from_pid(pid) {
                        out.push(ProcessInfo {
                            pid,
                            name: app.name,
                            path: app.path,
                            title: String::new(),
                        });
                    } else {
                        let name = wchar_to_string(&entry.szExeFile);
                        out.push(ProcessInfo {
                            pid,
                            name: name.clone(),
                            path: name,
                            title: String::new(),
                        });
                    }
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        out
    }
}

fn window_titles_by_pid() -> HashMap<u32, String> {
    let mut map = HashMap::new();
    unsafe {
        let _ = EnumWindows(Some(enum_windows_proc), LPARAM(&mut map as *mut _ as isize));
    }
    map
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let map = &mut *(lparam.0 as *mut HashMap<u32, String>);
    if IsWindowVisible(hwnd).as_bool() {
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len > 0 {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 {
                map.entry(pid)
                    .or_insert_with(|| String::from_utf16_lossy(&buf[..len as usize]));
            }
        }
    }
    BOOL(1)
}

fn wchar_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}
