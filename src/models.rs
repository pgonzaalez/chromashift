use serde::{Deserialize, Serialize};

pub const DEFAULT_PROFILE_ID: &str = "default";
pub const DEFAULT_TEMPERATURE_K: u32 = 6500;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ColorAdjustments {
    pub brightness: f32,
    pub contrast: f32,
    pub gamma: f32,
    pub gamma_r: f32,
    pub gamma_g: f32,
    pub gamma_b: f32,
    pub per_channel_gamma: bool,
    pub temperature: u32,
    /// Hue rotation in degrees, from -180 to 180.
    #[serde(default)]
    pub hue: f32,
    pub vibrance: f32,
    #[serde(default = "default_gain")]
    pub gain_r: f32,
    #[serde(default = "default_gain")]
    pub gain_g: f32,
    #[serde(default = "default_gain")]
    pub gain_b: f32,
}

fn default_gain() -> f32 {
    1.0
}

impl Default for ColorAdjustments {
    fn default() -> Self {
        Self {
            brightness: 1.0,
            contrast: 1.0,
            gamma: 1.0,
            gamma_r: 1.0,
            gamma_g: 1.0,
            gamma_b: 1.0,
            per_channel_gamma: false,
            temperature: DEFAULT_TEMPERATURE_K,
            hue: 0.0,
            vibrance: 0.0,
            gain_r: 1.0,
            gain_g: 1.0,
            gain_b: 1.0,
        }
    }
}

impl ColorAdjustments {
    pub fn clamped(mut self) -> Self {
        self.brightness = self.brightness.clamp(0.4, 1.6);
        self.contrast = self.contrast.clamp(0.4, 1.8);
        self.gamma = self.gamma.clamp(0.4, 2.8);
        self.gamma_r = self.gamma_r.clamp(0.4, 2.8);
        self.gamma_g = self.gamma_g.clamp(0.4, 2.8);
        self.gamma_b = self.gamma_b.clamp(0.4, 2.8);
        self.temperature = self.temperature.clamp(1000, 10000);
        self.hue = self.hue.clamp(-180.0, 180.0);
        self.vibrance = self.vibrance.clamp(0.0, 100.0);
        self.gain_r = self.gain_r.clamp(0.50, 1.20);
        self.gain_g = self.gain_g.clamp(0.50, 1.20);
        self.gain_b = self.gain_b.clamp(0.50, 1.20);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ColorProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default = "default_profile_accent")]
    pub accent: String,
    #[serde(default = "default_profile_icon")]
    pub icon: String,
    #[serde(flatten)]
    pub adjustments: ColorAdjustments,
}

fn default_profile_accent() -> String {
    "#0a84ff".into()
}

fn default_profile_icon() -> String {
    "spark".into()
}

pub const BUILTIN_PROFILE_IDS: [&str; 4] = ["default", "gaming", "night", "cinema"];

pub fn is_builtin_profile_id(id: &str) -> bool {
    BUILTIN_PROFILE_IDS.contains(&id)
}

impl ColorProfile {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        adjustments: ColorAdjustments,
    ) -> Self {
        let id = id.into();
        Self {
            builtin: is_builtin_profile_id(&id),
            accent: builtin_accent(&id),
            icon: builtin_icon(&id),
            id,
            name: name.into(),
            adjustments: adjustments.clamped(),
        }
    }
}

fn builtin_accent(id: &str) -> String {
    match id {
        "gaming" => "#32d74b".into(),
        "night" => "#ff9f0a".into(),
        "cinema" => "#bf5af2".into(),
        "default" => "#8e8e93".into(),
        _ => default_profile_accent(),
    }
}

fn builtin_icon(id: &str) -> String {
    match id {
        "gaming" => "game".into(),
        "night" => "moon".into(),
        "cinema" => "film".into(),
        "default" => "circle".into(),
        _ => default_profile_icon(),
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum AppColorMode {
    /// Apply the saved profile named by `profile_id`.
    #[default]
    Profile,
    /// Apply the adjustments stored on the rule itself.
    Custom,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AppLanguage {
    #[default]
    Es,
    En,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AppTheme {
    #[default]
    Dark,
    Light,
}

/// What the watcher last applied. `Desktop` is the neutral/default profile used
/// whenever the foreground app has no enabled rule of its own.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ActiveColorSource {
    #[default]
    Desktop,
    Profile,
    Custom,
    Manual,
}

fn default_enabled() -> bool {
    true
}

/// A per-application color binding.
///
/// Legacy configs only stored `profileId`. Missing fields default to an enabled
/// profile rule so existing files keep working.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppRule {
    pub id: String,
    pub executable: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub color_mode: AppColorMode,
    #[serde(default)]
    pub profile_id: String,
    #[serde(default)]
    pub adjustments: ColorAdjustments,
}

impl Default for AppRule {
    fn default() -> Self {
        Self {
            id: String::new(),
            executable: String::new(),
            label: String::new(),
            enabled: true,
            color_mode: AppColorMode::Profile,
            profile_id: String::new(),
            adjustments: ColorAdjustments::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum HotkeyAction {
    ActivateProfile { profile_id: String },
    ResetDefault,
    ToggleAutoSwitch,
    ToggleBypass,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyBinding {
    pub id: String,
    pub accelerator: String,
    pub action: HotkeyAction,
    #[serde(default = "default_hotkey_enabled")]
    pub enabled: bool,
}

fn default_hotkey_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub auto_switch: bool,
    pub start_with_windows: bool,
    pub restore_on_exit: bool,
    #[serde(default = "default_minimize_to_tray")]
    pub minimize_to_tray: bool,
    #[serde(default = "default_auto_update")]
    pub auto_update: bool,
    pub default_profile_id: String,
    #[serde(default)]
    pub language: AppLanguage,
    #[serde(default)]
    pub theme: AppTheme,
    /// Device name of the monitor that receives gamma changes, e.g. `\\.\DISPLAY1`.
    /// Empty means "use the primary display".
    #[serde(default)]
    pub target_display_id: String,
    /// When true, original gamma ramps are restored and saved monitor profiles stay intact.
    #[serde(default)]
    pub bypass: bool,
}

fn default_minimize_to_tray() -> bool {
    true
}

fn default_auto_update() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_switch: false,
            start_with_windows: false,
            restore_on_exit: true,
            minimize_to_tray: true,
            auto_update: true,
            default_profile_id: DEFAULT_PROFILE_ID.to_string(),
            language: AppLanguage::Es,
            theme: AppTheme::Dark,
            target_display_id: String::new(),
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub profiles: Vec<ColorProfile>,
    pub app_rules: Vec<AppRule>,
    pub hotkeys: Vec<HotkeyBinding>,
    pub settings: Settings,
    #[serde(default)]
    pub monitor_assignments: Vec<MonitorAssignment>,
    #[serde(default)]
    pub schedule: ScheduleSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MonitorAssignment {
    pub display_id: String,
    #[serde(default)]
    pub profile_id: String,
    #[serde(default)]
    pub adjustments: ColorAdjustments,
    #[serde(default)]
    pub source: ActiveColorSource,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_day_profile")]
    pub day_profile_id: String,
    #[serde(default = "default_night_profile")]
    pub night_profile_id: String,
    #[serde(default = "default_night_start")]
    pub night_start: String,
    #[serde(default = "default_night_end")]
    pub night_end: String,
    /// Empty means every connected display.
    #[serde(default)]
    pub display_ids: Vec<String>,
}

fn default_day_profile() -> String {
    DEFAULT_PROFILE_ID.to_string()
}

fn default_night_profile() -> String {
    "night".into()
}

fn default_night_start() -> String {
    "21:00".into()
}

fn default_night_end() -> String {
    "07:00".into()
}

impl Default for ScheduleSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            day_profile_id: default_day_profile(),
            night_profile_id: default_night_profile(),
            night_start: default_night_start(),
            night_end: default_night_end(),
            display_ids: Vec::new(),
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            profiles: vec![
                ColorProfile::new("default", "Default", ColorAdjustments::default()),
                ColorProfile::new(
                    "gaming",
                    "Gaming / FPS",
                    ColorAdjustments {
                        contrast: 1.12,
                        gamma: 1.05,
                        vibrance: 70.0,
                        ..ColorAdjustments::default()
                    },
                ),
                ColorProfile::new(
                    "night",
                    "Night / Reading",
                    ColorAdjustments {
                        brightness: 0.86,
                        temperature: 4200,
                        vibrance: 8.0,
                        ..ColorAdjustments::default()
                    },
                ),
                ColorProfile::new(
                    "cinema",
                    "Cinema",
                    ColorAdjustments {
                        contrast: 1.08,
                        temperature: 5600,
                        vibrance: 42.0,
                        ..ColorAdjustments::default()
                    },
                ),
            ],
            app_rules: Vec::new(),
            hotkeys: vec![
                HotkeyBinding {
                    id: "hk-reset".into(),
                    accelerator: "Ctrl+Alt+0".into(),
                    action: HotkeyAction::ResetDefault,
                    enabled: true,
                },
                HotkeyBinding {
                    id: "hk-gaming".into(),
                    accelerator: "Ctrl+Alt+1".into(),
                    action: HotkeyAction::ActivateProfile {
                        profile_id: "gaming".into(),
                    },
                    enabled: true,
                },
                HotkeyBinding {
                    id: "hk-night".into(),
                    accelerator: "Ctrl+Alt+2".into(),
                    action: HotkeyAction::ActivateProfile {
                        profile_id: "night".into(),
                    },
                    enabled: true,
                },
                HotkeyBinding {
                    id: "hk-cinema".into(),
                    accelerator: "Ctrl+Alt+3".into(),
                    action: HotkeyAction::ActivateProfile {
                        profile_id: "cinema".into(),
                    },
                    enabled: true,
                },
                HotkeyBinding {
                    id: "hk-toggle-auto".into(),
                    accelerator: "Ctrl+Alt+P".into(),
                    action: HotkeyAction::ToggleBypass,
                    enabled: true,
                },
            ],
            settings: Settings::default(),
            monitor_assignments: Vec::new(),
            schedule: ScheduleSettings::default(),
        }
    }
}

impl AppConfig {
    pub fn profile_by_id(&self, id: &str) -> Option<&ColorProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn default_profile(&self) -> ColorProfile {
        self.profile_by_id(&self.settings.default_profile_id)
            .cloned()
            .or_else(|| self.profile_by_id(DEFAULT_PROFILE_ID).cloned())
            .unwrap_or_else(|| {
                ColorProfile::new(DEFAULT_PROFILE_ID, "Default", ColorAdjustments::default())
            })
    }

    pub fn sanitize(mut self) -> Self {
        if self.profiles.is_empty() {
            self.profiles = AppConfig::default().profiles;
        }
        for profile in &mut self.profiles {
            profile.adjustments = profile.adjustments.clone().clamped();
            if profile.name.trim().is_empty() {
                profile.name = "Untitled".into();
            }
            profile.builtin = is_builtin_profile_id(&profile.id);
            if profile.accent.trim().is_empty() {
                profile.accent = builtin_accent(&profile.id);
            }
            if profile.icon.trim().is_empty() {
                profile.icon = builtin_icon(&profile.id);
            }
        }
        for builtin_id in BUILTIN_PROFILE_IDS {
            if self.profile_by_id(builtin_id).is_none() {
                if let Some(profile) = AppConfig::default()
                    .profiles
                    .into_iter()
                    .find(|item| item.id == builtin_id)
                {
                    self.profiles.push(profile);
                }
            }
        }
        if self
            .profile_by_id(&self.settings.default_profile_id)
            .is_none()
        {
            self.settings.default_profile_id = self
                .profiles
                .first()
                .map(|p| p.id.clone())
                .unwrap_or_else(|| DEFAULT_PROFILE_ID.to_string());
        }
        let profile_ids: Vec<String> = self.profiles.iter().map(|p| p.id.clone()).collect();
        for rule in &mut self.app_rules {
            rule.adjustments = rule.adjustments.clone().clamped();
            rule.executable = rule.executable.trim().to_string();
            rule.label = rule.label.trim().to_string();
        }
        self.app_rules.retain(|rule| {
            if rule.executable.is_empty() {
                return false;
            }
            match rule.color_mode {
                AppColorMode::Custom => true,
                AppColorMode::Profile => profile_ids.iter().any(|id| id == &rule.profile_id),
            }
        });
        self.settings.target_display_id = self.settings.target_display_id.trim().to_string();
        self.settings.auto_switch = false;
        for binding in &mut self.hotkeys {
            if binding.action == HotkeyAction::ToggleAutoSwitch {
                binding.action = HotkeyAction::ToggleBypass;
            }
        }
        for assignment in &mut self.monitor_assignments {
            assignment.display_id = assignment.display_id.trim().to_string();
            assignment.adjustments = assignment.adjustments.clone().clamped();
        }
        self.monitor_assignments
            .retain(|assignment| !assignment.display_id.is_empty());
        self.schedule = sanitize_schedule(self.schedule, &profile_ids);
        self
    }

    pub fn assignment_for(&self, display_id: &str) -> Option<&MonitorAssignment> {
        self.monitor_assignments
            .iter()
            .find(|assignment| assignment.display_id == display_id)
    }

    pub fn upsert_assignment(&mut self, assignment: MonitorAssignment) {
        if let Some(existing) = self
            .monitor_assignments
            .iter_mut()
            .find(|item| item.display_id == assignment.display_id)
        {
            *existing = assignment;
        } else {
            self.monitor_assignments.push(assignment);
        }
    }
}

fn sanitize_schedule(mut schedule: ScheduleSettings, profile_ids: &[String]) -> ScheduleSettings {
    if crate::schedule::parse_hhmm(&schedule.night_start).is_none() {
        schedule.night_start = default_night_start();
    }
    if crate::schedule::parse_hhmm(&schedule.night_end).is_none() {
        schedule.night_end = default_night_end();
    }
    if !profile_ids.iter().any(|id| id == &schedule.day_profile_id) {
        schedule.day_profile_id = default_day_profile();
    }
    if !profile_ids
        .iter()
        .any(|id| id == &schedule.night_profile_id)
    {
        schedule.night_profile_id = default_night_profile();
    }
    schedule.display_ids = schedule
        .display_ids
        .into_iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();
    schedule
}

/// Pick a connected display for gamma writes. A saved id that is no longer
/// present falls back to the primary monitor, then to the first enumerated one.
pub fn resolve_target_display_id(displays: &[DisplayInfo], preferred: &str) -> String {
    let preferred = preferred.trim();
    if !preferred.is_empty() {
        if let Some(display) = displays
            .iter()
            .find(|display| display.id == preferred || display.device_name == preferred)
        {
            return display.id.clone();
        }
    }
    displays
        .iter()
        .find(|display| display.primary || display.is_primary)
        .or_else(|| displays.first())
        .map(|display| display.id.clone())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub device_name: String,
    pub primary: bool,
    #[serde(default)]
    pub is_primary: bool,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub width: i32,
    #[serde(default)]
    pub height: i32,
}

impl DisplayInfo {
    #[cfg(any(test, not(windows)))]
    pub fn stub(
        id: impl Into<String>,
        name: impl Into<String>,
        primary: bool,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Self {
        let id = id.into();
        Self {
            device_name: id.clone(),
            id,
            name: name.into(),
            primary,
            is_primary: primary,
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuBackendStatus {
    pub vendor: String,
    pub available: bool,
    pub library: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendStatus {
    pub platform: String,
    pub gamma_available: bool,
    pub gamma_detail: String,
    pub displays: Vec<DisplayInfo>,
    pub gpu_backends: Vec<GpuBackendStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub path: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundApp {
    pub pid: u32,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeState {
    pub config: AppConfig,
    pub active_profile_id: String,
    #[serde(default)]
    pub active_rule_id: Option<String>,
    #[serde(default)]
    pub active_source: ActiveColorSource,
    pub auto_switch: bool,
    pub foreground: Option<ForegroundApp>,
    pub backend: BackendStatus,
    pub last_error: Option<String>,
    #[serde(default)]
    pub applied_adjustments: ColorAdjustments,
    #[serde(default)]
    pub applied_display_id: String,
    #[serde(default)]
    pub bypass: bool,
    #[serde(default)]
    pub schedule_period: Option<String>,
    #[serde(default)]
    pub schedule_next_switch: Option<String>,
}

pub type GammaRamp = [[u16; 256]; 3];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_hotkey_binding_defaults_to_enabled() {
        let binding: HotkeyBinding = serde_json::from_str(
            r#"{"id":"hk","accelerator":"Ctrl+Alt+1","action":{"type":"resetDefault"}}"#,
        )
        .unwrap();
        assert!(binding.enabled);
        assert_eq!(binding.action, HotkeyAction::ResetDefault);
    }
}
