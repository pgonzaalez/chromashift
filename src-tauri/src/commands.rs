use crate::backup::{export_backup, parse_backup};
use crate::engine::Engine;
use crate::hotkeys;
use crate::models::{AppConfig, BackendStatus, ColorAdjustments, ProcessInfo, RuntimeState};
use crate::safety::is_extreme_adjustments;
use crate::tray;
use crate::updater::GithubUpdateCheck;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn get_state(engine: State<Engine>) -> RuntimeState {
    engine.snapshot()
}

#[tauri::command]
pub fn save_config(
    app: AppHandle,
    engine: State<Engine>,
    config: AppConfig,
) -> Result<RuntimeState, String> {
    apply_autostart(&app, config.settings.start_with_windows)?;
    let state = engine.save_config(config)?;
    hotkeys::sync_from_engine(&app, &engine)?;
    tray::refresh_tray(&app);
    engine.emit_state(&app);
    Ok(state)
}

#[tauri::command]
pub fn apply_profile(
    app: AppHandle,
    engine: State<Engine>,
    profile_id: String,
) -> Result<RuntimeState, String> {
    let state = engine.apply_profile(&profile_id)?;
    tray::refresh_tray(&app);
    engine.emit_state(&app);
    Ok(state)
}

#[tauri::command]
pub fn preview_adjustments(
    engine: State<Engine>,
    adjustments: ColorAdjustments,
) -> Result<RuntimeState, String> {
    engine.preview_adjustments(adjustments)
}

#[tauri::command]
pub fn end_preview(engine: State<Engine>) -> Result<RuntimeState, String> {
    engine.end_preview()
}

#[tauri::command]
pub fn reset_default(app: AppHandle, engine: State<Engine>) -> Result<RuntimeState, String> {
    let state = engine.reset_default()?;
    tray::refresh_tray(&app);
    engine.emit_state(&app);
    Ok(state)
}

#[tauri::command]
pub fn set_auto_switch(
    app: AppHandle,
    engine: State<Engine>,
    enabled: bool,
) -> Result<RuntimeState, String> {
    let state = engine.set_auto_switch(enabled)?;
    tray::refresh_tray(&app);
    engine.emit_state(&app);
    Ok(state)
}

#[tauri::command]
pub fn list_processes(engine: State<Engine>) -> Vec<ProcessInfo> {
    engine.list_processes()
}

#[tauri::command]
pub fn get_backend_status(engine: State<Engine>) -> BackendStatus {
    engine.snapshot().backend
}

#[tauri::command]
pub fn curve_preview(engine: State<Engine>, adjustments: ColorAdjustments) -> Vec<[f32; 3]> {
    engine.curve_preview(adjustments)
}

#[tauri::command]
pub fn quit_app(app: AppHandle, engine: State<Engine>) {
    engine.restore_on_exit();
    app.exit(0);
}

#[tauri::command]
pub fn updater_configured(app: AppHandle) -> bool {
    crate::updater::pubkey_from_config(app.config())
        .map(|pubkey| crate::updater::updater_pubkey_configured(&pubkey))
        .unwrap_or(false)
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub fn confirm_color(
    app: AppHandle,
    engine: State<Engine>,
    adjustments: ColorAdjustments,
    display_id: String,
) -> Result<RuntimeState, String> {
    let state = engine.confirm_color(adjustments, display_id)?;
    tray::refresh_tray(&app);
    engine.emit_state(&app);
    Ok(state)
}

#[tauri::command]
pub fn revert_display(
    app: AppHandle,
    engine: State<Engine>,
    display_id: String,
    adjustments: ColorAdjustments,
    profile_id: String,
) -> Result<RuntimeState, String> {
    let state = engine.revert_display(display_id, adjustments, profile_id)?;
    tray::refresh_tray(&app);
    engine.emit_state(&app);
    Ok(state)
}

#[tauri::command]
pub fn reset_all_displays(app: AppHandle, engine: State<Engine>) -> Result<RuntimeState, String> {
    let state = engine.reset_all_displays()?;
    tray::refresh_tray(&app);
    engine.emit_state(&app);
    Ok(state)
}

#[tauri::command]
pub fn set_bypass(
    app: AppHandle,
    engine: State<Engine>,
    enabled: bool,
) -> Result<RuntimeState, String> {
    let state = engine.set_bypass(enabled)?;
    tray::refresh_tray(&app);
    engine.emit_state(&app);
    Ok(state)
}

#[tauri::command]
pub fn is_extreme_color(adjustments: ColorAdjustments) -> bool {
    is_extreme_adjustments(&adjustments)
}

#[tauri::command]
pub fn export_config(engine: State<Engine>) -> Result<String, String> {
    export_backup(&engine.config())
}

#[tauri::command]
pub fn import_config(
    app: AppHandle,
    engine: State<Engine>,
    json: String,
) -> Result<RuntimeState, String> {
    let config = parse_backup(&json)?;
    apply_autostart(&app, config.settings.start_with_windows)?;
    let state = engine.import_config(config)?;
    hotkeys::sync_from_engine(&app, &engine)?;
    tray::refresh_tray(&app);
    engine.emit_state(&app);
    Ok(state)
}

#[tauri::command]
pub async fn check_github_update(app: AppHandle) -> GithubUpdateCheck {
    let version = app.package_info().version.to_string();
    crate::updater::fetch_latest_release(&version).await
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    crate::updater::open_external_url(&url)
}

fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    let currently = manager.is_enabled().unwrap_or(false);
    if enabled && !currently {
        manager.enable().map_err(|e| e.to_string())?;
    } else if !enabled && currently {
        manager.disable().map_err(|e| e.to_string())?;
    }
    Ok(())
}
