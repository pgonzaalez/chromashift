use crate::ui::curve::paint_lut_curve;
use crate::ui::theme::{
    apply_theme, minimum_window_size, window_caption_colors, window_size_for_display, Palette,
};
use chromashift::autostart::apply_autostart;
use chromashift::backup::{export_backup, parse_backup};
use chromashift::engine::Engine;
#[cfg(windows)]
use chromashift::hotkeys::HotkeyCaptureEvent;
use chromashift::hotkeys::{format_accelerator, keycap_labels, HotkeyService};
use chromashift::i18n::{localized_profile_name, t, tf};
use chromashift::models::{
    AppConfig, AppLanguage, AppTheme, ColorAdjustments, HotkeyAction, HotkeyBinding, RuntimeState,
};
use chromashift::paths::APP_VERSION;
use chromashift::profiles::{
    create_custom_profile, delete_custom_profile, duplicate_profile, is_builtin_profile,
    rename_profile, PROFILE_ACCENTS,
};
use chromashift::session::{display_title, Session, View};
use chromashift::tray::{TrayCommand, TrayService};
use chromashift::updater::{
    download_installer, fetch_latest_release, is_installer_url_allowed, launch_installer,
    open_external_url, staged_installer_path, GithubUpdateCheck,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    input::{Input, InputState},
    popover::{Popover, PopoverState},
    slider::{Slider, SliderEvent, SliderState},
    spinner::Spinner,
    switch::Switch,
    Disableable, Icon, Selectable, Sizable, WindowExt,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

const APP_LOGO_PNG: &[u8] = include_bytes!("../../assets/128x128.png");
const APP_WINDOW_ICON_PNG: &[u8] = include_bytes!("../../assets/256x256.png");
const APP_FONT_TTF: &[u8] = include_bytes!("../../assets/fonts/Inter.ttf");

pub fn run() {
    if !chromashift::instance::claim_single_instance() {
        chromashift::crashlog::log_fatal(
            "another ChromaShift instance is already running; exiting",
        );
        return;
    }
    chromashift::crashlog::log_startup("single-instance lock acquired");
    chromashift::platform::set_app_user_model_id();
    chromashift::platform::refresh_shell_icons();
    chromashift::shell_cache::refresh_on_startup();
    application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            if let Err(err) = cx
                .text_system()
                .add_fonts(vec![std::borrow::Cow::Borrowed(APP_FONT_TTF)])
            {
                chromashift::crashlog::log_error(&format!("Inter font registration failed: {err}"));
            }
            apply_theme(AppTheme::Dark, cx);
            let mut window_size = window_size_for_display(cx);
            if let Some(width) = env_pixels("CHROMASHIFT_WIDTH") {
                window_size.width = width;
            }
            if let Some(height) = env_pixels("CHROMASHIFT_HEIGHT") {
                window_size.height = height;
            }
            let bounds = Bounds::centered(None, window_size, cx);
            open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some(format!("ChromaShift {APP_VERSION}").into()),
                        appears_transparent: false,
                        traffic_light_position: None,
                    }),
                    window_min_size: Some(minimum_window_size(cx)),
                    icon: window_icon(),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let view = cx.new(|cx| ChromaApp::new(window, cx));
                    cx.new(|cx| gpui_kit::component::Root::new(view, window, cx))
                },
            )
            .detach_and_log_err(cx);
        });
}

fn window_icon() -> Option<Arc<image::RgbaImage>> {
    image::load_from_memory(APP_WINDOW_ICON_PNG)
        .ok()
        .map(|image| Arc::new(image.into_rgba8()))
}

fn app_logo_image() -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, APP_LOGO_PNG.to_vec()))
}

fn app_logo(size: f32) -> impl IntoElement {
    img(app_logo_image())
        .w(px(size))
        .h(px(size))
        .rounded(px(size * 0.22))
        .flex_shrink_0()
}

fn env_pixels(name: &str) -> Option<Pixels> {
    std::env::var(name)
        .ok()
        .and_then(|raw| raw.parse::<f32>().ok())
        .filter(|value| *value >= 320.0)
        .map(px)
}

struct UpdateTaskResult {
    check: GithubUpdateCheck,
    installer: Option<std::path::PathBuf>,
    error: Option<String>,
}

struct SliderBank {
    brightness: Entity<SliderState>,
    contrast: Entity<SliderState>,
    gamma: Entity<SliderState>,
    temperature: Entity<SliderState>,
    hue: Entity<SliderState>,
    vibrance: Entity<SliderState>,
    gain_r: Entity<SliderState>,
    gain_g: Entity<SliderState>,
    gain_b: Entity<SliderState>,
    gamma_r: Entity<SliderState>,
    gamma_g: Entity<SliderState>,
    gamma_b: Entity<SliderState>,
}

pub struct ChromaApp {
    engine: Engine,
    session: Session,
    state: RuntimeState,
    sliders: SliderBank,
    profile_name: Entity<InputState>,
    edit_profile_name: Entity<InputState>,
    editing_profile: Option<String>,
    edit_profile_accent: String,
    edit_profile_adjustments: ColorAdjustments,
    profile_sliders: SliderBank,
    hotkeys: HotkeyService,
    hotkeys_suspended: bool,
    recording_hotkey: Option<String>,
    focus_handle: FocusHandle,
    tray: TrayService,
    foreground_rx: Receiver<chromashift::models::ForegroundApp>,
    update: Option<GithubUpdateCheck>,
    checking_update: bool,
    downloading_update: bool,
    pending_installer: Option<std::path::PathBuf>,
    dismissed_update_version: Option<String>,
    update_error: Option<String>,
    update_rx: Option<Receiver<UpdateTaskResult>>,
    last_applied: Option<(ColorAdjustments, String)>,
    hidden_to_tray: bool,
    applied_theme: AppTheme,
    applied_window_chrome: Option<AppTheme>,
    last_preview_at: Option<Instant>,
    preview_dirty: bool,
    last_shown_error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl ChromaApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (engine, foreground_rx) = Engine::initialize().expect("engine");
        let mut state = engine.snapshot();
        if env_theme().is_some() || env_language().is_some() {
            let mut config = state.config.clone();
            if let Some(theme) = env_theme() {
                config.settings.theme = theme;
            }
            if let Some(language) = env_language() {
                config.settings.language = language;
            }
            if let Ok(saved) = engine.save_config(config) {
                state = saved;
            }
        }
        apply_theme(state.config.settings.theme, cx);
        let mut session = Session::from_state(&state);
        if let Some(view) = env_view() {
            session.view = view;
        }
        let sliders = SliderBank::from_adjustments(&session.draft, cx);
        let profile_name = cx.new(|cx| InputState::new(window, cx).placeholder("Nombre"));
        let edit_profile_name = cx.new(|cx| InputState::new(window, cx).placeholder("Nombre"));
        let profile_sliders = SliderBank::from_adjustments(&ColorAdjustments::default(), cx);
        let mut hotkeys = HotkeyService::new();
        let hotkeys_suspended = session.view == View::Keys;
        if !hotkeys_suspended {
            let _ = hotkeys.sync(&state.config.hotkeys);
        }
        let tray = TrayService::new(&engine);
        if state.config.settings.start_with_windows {
            let _ = apply_autostart(true);
        }

        let applied_theme = state.config.settings.theme;
        let last_applied = Some((
            state.applied_adjustments.clone(),
            state.applied_display_id.clone(),
        ));
        if env_flag("CHROMASHIFT_PENDING") {
            session.set_draft(ColorAdjustments {
                brightness: 0.86,
                temperature: 4200,
                vibrance: 8.0,
                ..ColorAdjustments::default()
            });
        }
        let last_shown_error = state.last_error.clone();
        let mut app = Self {
            engine,
            session,
            state,
            sliders,
            profile_name,
            edit_profile_name,
            editing_profile: None,
            edit_profile_accent: PROFILE_ACCENTS[0].to_string(),
            edit_profile_adjustments: ColorAdjustments::default(),
            profile_sliders,
            hotkeys,
            hotkeys_suspended,
            recording_hotkey: None,
            focus_handle: cx.focus_handle(),
            tray,
            foreground_rx,
            update: None,
            checking_update: false,
            downloading_update: false,
            pending_installer: None,
            dismissed_update_version: None,
            update_error: None,
            update_rx: None,
            last_applied,
            hidden_to_tray: false,
            applied_theme,
            applied_window_chrome: None,
            last_preview_at: None,
            preview_dirty: false,
            last_shown_error,
            _subscriptions: Vec::new(),
        };
        app.bind_sliders(window, cx);
        app.bind_profile_sliders(window, cx);
        app.start_background(cx);
        window.focus(&app.focus_handle, cx);
        app
    }

    fn bind_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pairs: [(Entity<SliderState>, SliderField); 12] = [
            (self.sliders.brightness.clone(), SliderField::Brightness),
            (self.sliders.contrast.clone(), SliderField::Contrast),
            (self.sliders.gamma.clone(), SliderField::Gamma),
            (self.sliders.temperature.clone(), SliderField::Temperature),
            (self.sliders.hue.clone(), SliderField::Hue),
            (self.sliders.vibrance.clone(), SliderField::Vibrance),
            (self.sliders.gain_r.clone(), SliderField::GainR),
            (self.sliders.gain_g.clone(), SliderField::GainG),
            (self.sliders.gain_b.clone(), SliderField::GainB),
            (self.sliders.gamma_r.clone(), SliderField::GammaR),
            (self.sliders.gamma_g.clone(), SliderField::GammaG),
            (self.sliders.gamma_b.clone(), SliderField::GammaB),
        ];
        for (entity, field) in pairs {
            self._subscriptions.push(cx.subscribe_in(
                &entity,
                window,
                move |this, _, event: &SliderEvent, window, cx| {
                    if let SliderEvent::Change(value) = event {
                        this.apply_slider(field, value.start(), window, cx);
                        cx.notify();
                    }
                },
            ));
        }
    }

    fn bind_profile_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pairs: [(Entity<SliderState>, SliderField); 12] = [
            (
                self.profile_sliders.brightness.clone(),
                SliderField::Brightness,
            ),
            (self.profile_sliders.contrast.clone(), SliderField::Contrast),
            (self.profile_sliders.gamma.clone(), SliderField::Gamma),
            (
                self.profile_sliders.temperature.clone(),
                SliderField::Temperature,
            ),
            (self.profile_sliders.hue.clone(), SliderField::Hue),
            (self.profile_sliders.vibrance.clone(), SliderField::Vibrance),
            (self.profile_sliders.gain_r.clone(), SliderField::GainR),
            (self.profile_sliders.gain_g.clone(), SliderField::GainG),
            (self.profile_sliders.gain_b.clone(), SliderField::GainB),
            (self.profile_sliders.gamma_r.clone(), SliderField::GammaR),
            (self.profile_sliders.gamma_g.clone(), SliderField::GammaG),
            (self.profile_sliders.gamma_b.clone(), SliderField::GammaB),
        ];
        for (entity, field) in pairs {
            self._subscriptions.push(cx.subscribe_in(
                &entity,
                window,
                move |this, _, event: &SliderEvent, window, cx| {
                    if let SliderEvent::Change(value) = event {
                        this.apply_profile_slider(field, value.start(), window, cx);
                        cx.notify();
                    }
                },
            ));
        }
    }

    fn apply_profile_slider(
        &mut self,
        field: SliderField,
        value: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut next = self.edit_profile_adjustments.clone();
        match field {
            SliderField::Brightness => next.brightness = value / 100.0,
            SliderField::Contrast => next.contrast = value / 100.0,
            SliderField::Gamma => next.gamma = value / 100.0,
            SliderField::Temperature => next.temperature = value.round() as u32,
            SliderField::Hue => next.hue = value,
            SliderField::Vibrance => next.vibrance = value,
            SliderField::GainR => next.gain_r = value / 100.0,
            SliderField::GainG => next.gain_g = value / 100.0,
            SliderField::GainB => next.gain_b = value / 100.0,
            SliderField::GammaR => next.gamma_r = value / 100.0,
            SliderField::GammaG => next.gamma_g = value / 100.0,
            SliderField::GammaB => next.gamma_b = value / 100.0,
        }
        self.edit_profile_adjustments = next.clamped();
        self.preview_dirty = true;
        self.flush_preview(Some(window), cx);
    }

    fn set_edit_profile_adjustments(
        &mut self,
        next: ColorAdjustments,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_profile_adjustments = next.clamped();
        self.sync_profile_sliders(window, cx);
        self.preview_dirty = true;
        self.flush_preview(Some(window), cx);
    }

    fn sync_profile_sliders(&self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = &self.edit_profile_adjustments;
        set_slider(
            &self.profile_sliders.brightness,
            draft.brightness * 100.0,
            window,
            cx,
        );
        set_slider(
            &self.profile_sliders.contrast,
            draft.contrast * 100.0,
            window,
            cx,
        );
        set_slider(&self.profile_sliders.gamma, draft.gamma * 100.0, window, cx);
        set_slider(
            &self.profile_sliders.temperature,
            draft.temperature as f32,
            window,
            cx,
        );
        set_slider(&self.profile_sliders.hue, draft.hue, window, cx);
        set_slider(&self.profile_sliders.vibrance, draft.vibrance, window, cx);
        set_slider(
            &self.profile_sliders.gain_r,
            draft.gain_r * 100.0,
            window,
            cx,
        );
        set_slider(
            &self.profile_sliders.gain_g,
            draft.gain_g * 100.0,
            window,
            cx,
        );
        set_slider(
            &self.profile_sliders.gain_b,
            draft.gain_b * 100.0,
            window,
            cx,
        );
        set_slider(
            &self.profile_sliders.gamma_r,
            draft.gamma_r * 100.0,
            window,
            cx,
        );
        set_slider(
            &self.profile_sliders.gamma_g,
            draft.gamma_g * 100.0,
            window,
            cx,
        );
        set_slider(
            &self.profile_sliders.gamma_b,
            draft.gamma_b * 100.0,
            window,
            cx,
        );
    }

    fn start_background(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            if this
                .update(cx, |app, cx| {
                    app.poll(cx);
                    cx.notify();
                })
                .is_err()
            {
                break;
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1200))
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.state.config.settings.auto_update {
                    app.start_update_check(cx);
                }
            });
        })
        .detach();
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        while let Ok(foreground) = self.foreground_rx.try_recv() {
            let _ = self.engine.handle_foreground(foreground);
        }
        let _ = self.engine.tick_schedule();
        self.update_hotkey_suspension();
        if self.recording_hotkey.is_none() {
            self.hotkeys.end_capture();
        }
        if self.hotkeys_suspended {
            self.hotkeys.discard_pending();
        } else if self.hotkeys.poll(&self.engine) {
            self.refresh_from_engine();
        }
        for command in self.tray.poll() {
            self.handle_tray(command, cx);
        }
        if self.session.safety.is_some() && self.session.tick_safety() {
            self.revert_safety();
        }
        if self.preview_dirty {
            self.flush_preview(None, cx);
        }
        self.poll_update_task(cx);
        self.refresh_from_engine();
        self.tray.refresh(&self.engine);
    }

    fn handle_tray(&mut self, command: TrayCommand, cx: &mut Context<Self>) {
        match command {
            TrayCommand::Show => {
                self.hidden_to_tray = false;
            }
            TrayCommand::Quit => {
                self.engine.restore_on_exit();
                cx.quit();
            }
            TrayCommand::Reset => {
                let _ = self.engine.reset_default();
            }
            TrayCommand::ResetAll => {
                let _ = self.engine.reset_all_displays();
            }
            TrayCommand::ToggleBypass => {
                let _ = self.engine.toggle_bypass();
            }
            TrayCommand::ApplyProfile(id) => {
                let _ = self.engine.apply_profile(&id);
            }
        }
        self.refresh_from_engine();
    }

    fn update_hotkey_suspension(&mut self) {
        let suspend = self.session.view == View::Keys;
        if suspend == self.hotkeys_suspended {
            return;
        }
        self.hotkeys_suspended = suspend;
        if suspend {
            let _ = self.hotkeys.sync(&[]);
        } else {
            let _ = self.hotkeys.sync(&self.state.config.hotkeys);
        }
    }

    fn refresh_from_engine(&mut self) {
        let next = self.engine.snapshot();
        let previous = self.last_applied.clone().map(|(adjustments, display_id)| {
            chromashift::session::HistoryEntry {
                adjustments,
                display_id,
            }
        });
        self.session.sync_from_applied(&next, previous.as_ref());
        self.last_applied = Some((
            next.applied_adjustments.clone(),
            next.applied_display_id.clone(),
        ));
        if next.last_error != self.last_shown_error {
            self.last_shown_error = next.last_error.clone();
        }
        self.state = next;
    }

    fn apply_slider(
        &mut self,
        field: SliderField,
        value: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut next = self.session.draft.clone();
        match field {
            SliderField::Brightness => next.brightness = value / 100.0,
            SliderField::Contrast => next.contrast = value / 100.0,
            SliderField::Gamma => next.gamma = value / 100.0,
            SliderField::Temperature => next.temperature = value.round() as u32,
            SliderField::Hue => next.hue = value,
            SliderField::Vibrance => next.vibrance = value,
            SliderField::GainR => next.gain_r = value / 100.0,
            SliderField::GainG => next.gain_g = value / 100.0,
            SliderField::GainB => next.gain_b = value / 100.0,
            SliderField::GammaR => next.gamma_r = value / 100.0,
            SliderField::GammaG => next.gamma_g = value / 100.0,
            SliderField::GammaB => next.gamma_b = value / 100.0,
        }
        self.session.set_draft(next);
        self.preview_dirty = true;
        self.flush_preview(Some(window), cx);
    }

    fn flush_preview(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if !self.preview_dirty && window.is_none() {
            return;
        }
        let due = self
            .last_preview_at
            .map(|stamp| stamp.elapsed() >= Duration::from_millis(40))
            .unwrap_or(true);
        if !due {
            return;
        }
        let adjustments = if self.editing_profile.is_some() {
            self.edit_profile_adjustments.clone()
        } else {
            self.session.draft.clone()
        };
        match self
            .engine
            .preview_adjustments(adjustments, self.session.draft_display_id.clone())
        {
            Ok(state) => {
                self.last_preview_at = Some(Instant::now());
                self.preview_dirty = false;
                self.state = state;
            }
            Err(err) => {
                self.preview_dirty = false;
                self.last_shown_error = Some(err.clone());
                if let Some(window) = window {
                    window.push_notification(err, cx);
                }
            }
        }
    }

    fn preview_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_dirty = true;
        self.last_preview_at = None;
        self.flush_preview(Some(window), cx);
    }

    fn sync_sliders(&self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = &self.session.draft;
        set_slider(
            &self.sliders.brightness,
            draft.brightness * 100.0,
            window,
            cx,
        );
        set_slider(&self.sliders.contrast, draft.contrast * 100.0, window, cx);
        set_slider(&self.sliders.gamma, draft.gamma * 100.0, window, cx);
        set_slider(
            &self.sliders.temperature,
            draft.temperature as f32,
            window,
            cx,
        );
        set_slider(&self.sliders.hue, draft.hue, window, cx);
        set_slider(&self.sliders.vibrance, draft.vibrance, window, cx);
        set_slider(&self.sliders.gain_r, draft.gain_r * 100.0, window, cx);
        set_slider(&self.sliders.gain_g, draft.gain_g * 100.0, window, cx);
        set_slider(&self.sliders.gain_b, draft.gain_b * 100.0, window, cx);
        set_slider(&self.sliders.gamma_r, draft.gamma_r * 100.0, window, cx);
        set_slider(&self.sliders.gamma_g, draft.gamma_g * 100.0, window, cx);
        set_slider(&self.sliders.gamma_b, draft.gamma_b * 100.0, window, cx);
    }

    fn update_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        mutate: impl FnOnce(&mut chromashift::models::Settings),
    ) {
        let mut config = self.state.config.clone();
        mutate(&mut config.settings);
        if self.persist(config) {
            self.sync_theme(cx);
        } else {
            window.push_notification(t(self.lang(), "toast.error").to_string(), cx);
        }
        cx.notify();
    }

    fn persist(&mut self, config: AppConfig) -> bool {
        let start = config.settings.start_with_windows;
        match self.engine.save_config(config) {
            Ok(state) => {
                let _ = apply_autostart(start);
                if self.hotkeys_suspended {
                    let _ = self.hotkeys.sync(&[]);
                } else {
                    let _ = self.hotkeys.sync(&state.config.hotkeys);
                }
                self.state = state;
                true
            }
            Err(_) => false,
        }
    }

    fn confirm_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let previous_assignment = self
            .state
            .config
            .assignment_for(&self.session.draft_display_id)
            .cloned();
        let previous_adjustments = previous_assignment
            .as_ref()
            .map(|item| item.adjustments.clone())
            .unwrap_or_else(|| {
                if self.session.draft_display_id == self.state.applied_display_id {
                    self.state.applied_adjustments.clone()
                } else {
                    ColorAdjustments::default()
                }
            });
        let previous_profile_id = previous_assignment
            .map(|item| item.profile_id)
            .unwrap_or_default();
        match self.engine.confirm_color(
            self.session.draft.clone(),
            self.session.draft_display_id.clone(),
        ) {
            Ok(state) => {
                self.preview_dirty = false;
                let display = state
                    .backend
                    .displays
                    .iter()
                    .find(|item| item.id == state.applied_display_id);
                let name = display
                    .map(|item| item.name.clone())
                    .unwrap_or_else(|| t(self.lang(), "display.unknown"));
                window.push_notification(tf(self.lang(), "toast.applied", &[("name", name)]), cx);
                let applied_draft = self.session.draft.clone();
                self.session.begin_safety_if_needed(
                    previous_adjustments,
                    previous_profile_id,
                    state.applied_display_id.clone(),
                    &applied_draft,
                );
                self.state = state;
                self.session.draft = self.state.applied_adjustments.clone();
                self.session.draft_display_id = self.state.applied_display_id.clone();
            }
            Err(err) => {
                window.push_notification(error_toast(self.lang(), &err), cx);
            }
        }
    }

    fn revert_safety(&mut self) {
        let Some(safety) = self.session.safety.clone() else {
            return;
        };
        let _ = self.engine.revert_display(
            safety.display_id,
            safety.previous_adjustments.clone(),
            safety.previous_profile_id,
        );
        self.session.draft = safety.previous_adjustments;
        self.session.keep_safety();
        self.refresh_from_engine();
    }

    fn check_updates(&mut self, cx: &mut Context<Self>) {
        self.start_update_check(cx);
    }

    /// Only checks GitHub Releases in the background. Downloads and installs
    /// happen exclusively after the user presses the update button.
    fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if self.checking_update || self.downloading_update {
            return;
        }
        self.checking_update = true;
        self.update_error = None;
        cx.notify();
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        let current = APP_VERSION.to_string();
        std::thread::spawn(move || {
            let check = fetch_latest_release(&current);
            let _ = tx.send(UpdateTaskResult {
                check,
                installer: None,
                error: None,
            });
        });
    }

    fn start_update_install(&mut self, cx: &mut Context<Self>) {
        if self.checking_update || self.downloading_update || self.pending_installer.is_some() {
            return;
        }
        let Some(check) = self.update.clone() else {
            return;
        };
        let Some(url) = check
            .download_url
            .clone()
            .filter(|url| is_installer_url_allowed(url))
        else {
            if let Some(url) = check.release_url.as_deref() {
                let _ = open_external_url(url);
            }
            return;
        };
        let Some(checksum_url) = check.checksum_url.clone() else {
            // Refuse to install an executable without a published checksum.
            self.update_error = Some("the release does not publish a SHA-256 checksum".into());
            cx.notify();
            return;
        };
        self.downloading_update = true;
        self.dismissed_update_version = None;
        self.update_error = None;
        cx.notify();
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        let version = check.latest_version.clone().unwrap_or_default();
        std::thread::spawn(move || {
            let dest = staged_installer_path(&version);
            let mut installer = None;
            let mut error = None;
            match download_installer(&url, &checksum_url, &dest) {
                Ok(_) => installer = Some(dest),
                Err(err) => error = Some(err),
            }
            let _ = tx.send(UpdateTaskResult {
                check,
                installer,
                error,
            });
        });
    }

    fn poll_update_task(&mut self, cx: &mut Context<Self>) {
        let Some(rx) = &self.update_rx else {
            return;
        };
        let Ok(result) = rx.try_recv() else {
            return;
        };
        self.update_rx = None;
        self.checking_update = false;
        self.downloading_update = false;
        self.update = Some(result.check);
        self.update_error = result.error;
        if let Some(installer) = result.installer {
            // The update is staged and verified. Never restart on our own:
            // the user presses "Restart to update" when they are ready.
            self.pending_installer = Some(installer);
            self.dismissed_update_version = None;
        }
        cx.notify();
    }

    fn restart_to_apply_update(&mut self, cx: &mut Context<Self>) {
        if self.downloading_update {
            return;
        }
        let Some(installer) = self.pending_installer.clone() else {
            return;
        };
        if let Err(err) = self.begin_install(&installer, cx) {
            self.update_error = Some(err);
            cx.notify();
        }
    }

    fn begin_install(
        &mut self,
        installer: &std::path::Path,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        chromashift::crashlog::log_startup(&format!(
            "installing update from {}",
            installer.display()
        ));
        if self.state.config.settings.restore_on_exit {
            self.engine.restore_on_exit();
        }
        launch_installer(installer)?;
        cx.quit();
        Ok(())
    }

    fn lang(&self) -> AppLanguage {
        self.state.config.settings.language
    }

    fn dark(&self) -> bool {
        self.state.config.settings.theme == AppTheme::Dark
    }

    fn sync_theme(&mut self, cx: &mut Context<Self>) {
        let theme = self.state.config.settings.theme;
        if theme != self.applied_theme {
            apply_theme(theme, cx);
            self.applied_theme = theme;
        }
    }

    fn sync_window_chrome(&mut self, window: &Window) {
        let theme = self.state.config.settings.theme;
        if self.applied_window_chrome == Some(theme) {
            return;
        }
        let (caption, text) = window_caption_colors(theme);
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = <Window as HasWindowHandle>::window_handle(window) {
                if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                    chromashift::platform::style_window_caption(
                        win32.hwnd.get(),
                        theme != AppTheme::Light,
                        caption,
                        text,
                    );
                }
            }
        }
        #[cfg(not(windows))]
        let _ = (caption, text, window);
        self.applied_window_chrome = Some(theme);
    }
}

impl SliderBank {
    fn from_adjustments(adjustments: &ColorAdjustments, cx: &mut Context<ChromaApp>) -> Self {
        Self {
            brightness: slider(cx, 40.0, 160.0, adjustments.brightness * 100.0, 1.0),
            contrast: slider(cx, 40.0, 180.0, adjustments.contrast * 100.0, 1.0),
            gamma: slider(cx, 40.0, 280.0, adjustments.gamma * 100.0, 1.0),
            temperature: slider(cx, 1000.0, 10000.0, adjustments.temperature as f32, 50.0),
            hue: slider(cx, -180.0, 180.0, adjustments.hue, 1.0),
            vibrance: slider(cx, 0.0, 100.0, adjustments.vibrance, 1.0),
            gain_r: slider(cx, 50.0, 120.0, adjustments.gain_r * 100.0, 1.0),
            gain_g: slider(cx, 50.0, 120.0, adjustments.gain_g * 100.0, 1.0),
            gain_b: slider(cx, 50.0, 120.0, adjustments.gain_b * 100.0, 1.0),
            gamma_r: slider(cx, 40.0, 280.0, adjustments.gamma_r * 100.0, 1.0),
            gamma_g: slider(cx, 40.0, 280.0, adjustments.gamma_g * 100.0, 1.0),
            gamma_b: slider(cx, 40.0, 280.0, adjustments.gamma_b * 100.0, 1.0),
        }
    }
}

fn slider(
    cx: &mut Context<ChromaApp>,
    min: f32,
    max: f32,
    value: f32,
    step: f32,
) -> Entity<SliderState> {
    cx.new(|_| {
        SliderState::new()
            .min(min)
            .max(max)
            .default_value(value)
            .step(step)
    })
}

fn set_slider(state: &Entity<SliderState>, value: f32, window: &mut Window, cx: &mut App) {
    state.update(cx, |slider, cx| {
        slider.set_value(value, window, cx);
    });
}

#[derive(Clone, Copy)]
enum SliderField {
    Brightness,
    Contrast,
    Gamma,
    Temperature,
    Hue,
    Vibrance,
    GainR,
    GainG,
    GainB,
    GammaR,
    GammaG,
    GammaB,
}

fn env_flag(name: &str) -> bool {
    matches!(
        std::env::var(name).ok().as_deref(),
        Some("1" | "true" | "TRUE" | "yes")
    )
}

fn env_theme() -> Option<AppTheme> {
    match std::env::var("CHROMASHIFT_THEME")
        .ok()?
        .to_ascii_lowercase()
        .as_str()
    {
        "light" => Some(AppTheme::Light),
        "dark" => Some(AppTheme::Dark),
        _ => None,
    }
}

fn env_language() -> Option<AppLanguage> {
    match std::env::var("CHROMASHIFT_LANG")
        .ok()?
        .to_ascii_lowercase()
        .as_str()
    {
        "en" => Some(AppLanguage::En),
        "es" => Some(AppLanguage::Es),
        _ => None,
    }
}

fn env_view() -> Option<View> {
    match std::env::var("CHROMASHIFT_VIEW")
        .ok()?
        .to_ascii_lowercase()
        .as_str()
    {
        "color" => Some(View::Color),
        "profiles" => Some(View::Profiles),
        "keys" | "hotkeys" => Some(View::Keys),
        "settings" => Some(View::Settings),
        _ => None,
    }
}

impl Focusable for ChromaApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ChromaApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_theme(cx);
        self.sync_window_chrome(window);
        self.sync_sliders(window, cx);
        let lang = self.lang();
        let palette = Palette::from_theme(self.state.config.settings.theme);
        let pending = self.session.has_pending(&self.state);
        let viewport = window.viewport_size();
        let stacked = viewport.width < px(820.);
        let compact_header = viewport.width < px(980.);
        let show_wordmark = viewport.width >= px(860.);

        div()
            .id("chromashift-root")
            .track_focus(&self.focus_handle)
            .size_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(palette.canvas)
            .text_color(palette.text)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_key(event, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.capture_hotkey_mouse(event, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.capture_hotkey_mouse(event, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.capture_hotkey_mouse(event, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.capture_hotkey_mouse(event, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.capture_hotkey_mouse(event, window, cx);
                }),
            )
            .child(self.render_toolbar(lang, palette, compact_header, show_wordmark, cx))
            .when(self.state.bypass, |el| {
                el.child(self.render_bypass_banner(lang, palette, cx))
            })
            .child(
                div()
                    .id("workspace")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_y_scroll()
                    .px_5()
                    .pt_5()
                    .pb_5()
                    .flex()
                    // Let the content column keep its natural height. A stretched
                    // flex child matches the viewport, leaving nothing to scroll.
                    .items_start()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(860.))
                            .min_w_0()
                            .child(match self.session.view {
                                View::Color => self
                                    .render_color(lang, palette, stacked, cx)
                                    .into_any_element(),
                                View::Profiles => {
                                    self.render_profiles(lang, palette, cx).into_any_element()
                                }
                                View::Keys => {
                                    self.render_keys(lang, palette, cx).into_any_element()
                                }
                                View::Settings => {
                                    self.render_settings(lang, palette, cx).into_any_element()
                                }
                            }),
                    ),
            )
            .when(pending && self.session.safety.is_none(), |el| {
                el.child(self.render_pending(lang, palette, cx))
            })
            .when(self.session.safety.is_some(), |el| {
                el.child(self.render_safety(lang, palette, cx))
            })
            .when(self.show_update_popup(), |el| {
                el.child(self.render_update_popup(lang, palette, cx))
            })
    }
}

impl ChromaApp {
    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.safety.is_some() {
            return;
        }
        if self.recording_hotkey.is_some() {
            self.capture_hotkey(event, window, cx);
            return;
        }
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        if (mods.control || mods.platform) && key.eq_ignore_ascii_case("z") && !mods.shift {
            self.session.undo();
            self.preview_now(window, cx);
            cx.notify();
            return;
        }
        if (mods.control || mods.platform)
            && (key.eq_ignore_ascii_case("y") || (key.eq_ignore_ascii_case("z") && mods.shift))
        {
            self.session.redo();
            self.preview_now(window, cx);
            cx.notify();
            return;
        }
        if key == "enter" && self.session.has_pending(&self.state) {
            self.confirm_draft(window, cx);
            cx.notify();
        }
        if key == "escape" && self.session.has_pending(&self.state) {
            self.discard_draft(window, cx);
            cx.notify();
        }
    }

    fn render_toolbar(
        &self,
        lang: AppLanguage,
        palette: Palette,
        compact: bool,
        show_wordmark: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let nav = [
            (View::Color, "nav.color", IconName::Palette),
            (View::Profiles, "nav.profiles", IconName::Layers),
            (View::Keys, "nav.hotkeys", IconName::Keyboard),
            (View::Settings, "nav.settings", IconName::Settings),
        ];
        let dark = self.dark();
        let nav_pad = if compact { px(9.) } else { px(12.) };
        div()
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .h(px(58.))
            .px_4()
            .bg(palette.canvas)
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(app_logo(24.))
                    .when(show_wordmark, |el| {
                        el.child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .whitespace_nowrap()
                                .child("ChromaShift"),
                        )
                    }),
            )
            .child(div().flex_1().min_w_0())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .h(px(38.))
                    .p(px(4.))
                    .rounded_full()
                    .bg(palette.track)
                    .border_1()
                    .border_color(palette.border)
                    .flex_shrink_0()
                    .children(nav.into_iter().map(|(view, key, icon)| {
                        let active = self.session.view == view;
                        div()
                            .id(SharedString::from(format!("nav-{key}")))
                            .h(px(28.))
                            .px(nav_pad)
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .cursor_pointer()
                            .whitespace_nowrap()
                            .bg(if active {
                                palette.segment
                            } else {
                                rgba(0x00000000)
                            })
                            .border_1()
                            .border_color(if active {
                                palette.segment_border
                            } else {
                                rgba(0x00000000)
                            })
                            .text_color(if active { palette.text } else { palette.muted })
                            .text_xs()
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .hover(|style| {
                                if active {
                                    style.bg(palette.segment)
                                } else {
                                    style.bg(palette.hover).text_color(palette.text)
                                }
                            })
                            .child(Icon::new(icon).with_size(px(14.)).text_color(if active {
                                palette.accent
                            } else {
                                palette.muted
                            }))
                            .child(t(lang, key).to_string())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if view != View::Profiles && this.editing_profile.is_some() {
                                    this.cancel_edit_profile(cx);
                                }
                                this.session.view = view;
                                if view != View::Keys {
                                    this.recording_hotkey = None;
                                    this.hotkeys.end_capture();
                                }
                                this.update_hotkey_suspension();
                                cx.notify();
                            }))
                    })),
            )
            .child(div().flex_1().min_w_0())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(
                        div()
                            .id("theme-toggle")
                            .h(px(36.))
                            .px_3()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .bg(palette.track)
                            .border_1()
                            .border_color(palette.border)
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette.text)
                            .whitespace_nowrap()
                            .hover(|style| style.bg(palette.hover))
                            .child(
                                Icon::new(if dark { IconName::Sun } else { IconName::Moon })
                                    .with_size(px(14.))
                                    .text_color(palette.muted),
                            )
                            .child(if dark {
                                t(lang, "settings.light")
                            } else {
                                t(lang, "settings.dark")
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                let next = if this.dark() {
                                    AppTheme::Light
                                } else {
                                    AppTheme::Dark
                                };
                                this.update_settings(window, cx, |settings| {
                                    settings.theme = next;
                                });
                            })),
                    )
                    .child(self.segmented_language(lang, palette, cx)),
            )
    }

    fn segmented_language(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        segmented_track(palette)
            .child(segment_button(
                "lang-es",
                "ES",
                lang == AppLanguage::Es,
                palette,
                cx.listener(|this: &mut ChromaApp, _, window, cx| {
                    this.update_settings(window, cx, |settings| {
                        settings.language = AppLanguage::Es;
                    });
                }),
            ))
            .child(segment_button(
                "lang-en",
                "EN",
                lang == AppLanguage::En,
                palette,
                cx.listener(|this: &mut ChromaApp, _, window, cx| {
                    this.update_settings(window, cx, |settings| {
                        settings.language = AppLanguage::En;
                    });
                }),
            ))
    }

    fn render_color(
        &self,
        lang: AppLanguage,
        palette: Palette,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let draft = self.session.draft.clone();
        let status_color = if self.state.bypass {
            palette.danger
        } else {
            palette.accent
        };
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .child(page_header(
                        t(lang, "color.title"),
                        t(lang, "color.subtitle"),
                        palette,
                    ))
                    .child(
                        div()
                            .h(px(30.))
                            .px_3()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
                            .bg(palette.card)
                            .border_1()
                            .border_color(if self.state.bypass {
                                palette.danger.opacity(0.45)
                            } else {
                                palette.border
                            })
                            .child(
                                div()
                                    .w(px(7.))
                                    .h(px(7.))
                                    .rounded_full()
                                    .flex_shrink_0()
                                    .bg(status_color),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if self.state.bypass {
                                        palette.danger
                                    } else {
                                        palette.text
                                    })
                                    .whitespace_nowrap()
                                    .child(format!(
                                        "{} · {}",
                                        t(lang, "app.active"),
                                        active_label(&self.state, lang)
                                    )),
                            ),
                    ),
            )
            .child(self.render_color_actions(lang, palette, cx))
            .child(section_block(
                t(lang, "section.presets"),
                palette,
                self.render_presets(lang, palette, cx),
            ))
            .child(if stacked {
                div()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .w_full()
                    .min_w_0()
                    .child(self.render_curve_card(lang, palette, draft.clone()))
                    .child(section_block(
                        t(lang, "section.adjustments"),
                        palette,
                        self.render_sliders(lang, palette, cx),
                    ))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .gap_5()
                    .w_full()
                    .min_w_0()
                    .child(div().flex_1().min_w_0().child(self.render_curve_card(
                        lang,
                        palette,
                        draft.clone(),
                    )))
                    .child(div().flex_1().min_w_0().child(section_block(
                        t(lang, "section.adjustments"),
                        palette,
                        self.render_sliders(lang, palette, cx),
                    )))
                    .into_any_element()
            })
    }

    fn render_curve_card(
        &self,
        lang: AppLanguage,
        palette: Palette,
        adjustments: ColorAdjustments,
    ) -> impl IntoElement {
        let dark = self.dark();
        section_block(
            t(lang, "section.curve"),
            palette,
            grouped_card(
                palette,
                div()
                    .p_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(palette.muted)
                            .mb_3()
                            .whitespace_normal()
                            .child(t(lang, "color.curveHint")),
                    )
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                paint_lut_curve(bounds, &adjustments, dark, window);
                            },
                        )
                        .w_full()
                        .h(px(220.)),
                    ),
            ),
        )
    }

    fn render_color_actions(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .w_full()
            .min_w_0()
            .child(self.render_monitor_pills(lang, palette, cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("undo")
                            .small()
                            .ghost()
                            .icon(IconName::Undo2)
                            .label(t(lang, "history.undo"))
                            .disabled(self.session.past.is_empty())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.session.undo();
                                this.preview_now(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("redo")
                            .small()
                            .ghost()
                            .icon(IconName::Redo2)
                            .label(t(lang, "history.redo"))
                            .disabled(self.session.future.is_empty())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.session.redo();
                                this.preview_now(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("neutral")
                            .small()
                            .icon(IconName::RotateCcw)
                            .label(t(lang, "color.resetNeutral"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.session.set_draft(ColorAdjustments::default());
                                this.preview_now(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("reset-all")
                            .small()
                            .icon(IconName::Monitor)
                            .label(t(lang, "app.resetAll"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let _ = this.engine.reset_all_displays();
                                this.refresh_from_engine();
                                window.push_notification(
                                    t(this.lang(), "toast.resetAll").to_string(),
                                    cx,
                                );
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("bypass")
                            .small()
                            .when(self.state.bypass, |button| button.danger())
                            .icon(if self.state.bypass {
                                IconName::Play
                            } else {
                                IconName::Pause
                            })
                            .label(if self.state.bypass {
                                t(lang, "app.resume")
                            } else {
                                t(lang, "app.bypass")
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                let enabled = !this.state.bypass;
                                let _ = this.engine.set_bypass(enabled);
                                this.refresh_from_engine();
                                window.push_notification(
                                    t(
                                        this.lang(),
                                        if enabled {
                                            "toast.bypassOn"
                                        } else {
                                            "toast.bypassOff"
                                        },
                                    )
                                    .to_string(),
                                    cx,
                                );
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_monitor_pills(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.state.backend.displays.is_empty() {
            return div()
                .text_sm()
                .text_color(palette.muted)
                .child(t(lang, "display.none"))
                .into_any_element();
        }
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .min_w_0()
            .children(
                self.state
                    .backend
                    .displays
                    .iter()
                    .enumerate()
                    .map(|(index, display)| {
                        let selected = display.id == self.session.draft_display_id;
                        let id = display.id.clone();
                        let title = display_title(display, index + 1, lang == AppLanguage::Es);
                        div()
                            .id(SharedString::from(format!("display-pill-{}", display.id)))
                            .h(px(30.))
                            .px_3()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .cursor_pointer()
                            .bg(if selected {
                                palette.accent_soft
                            } else {
                                palette.card
                            })
                            .border_1()
                            .border_color(if selected {
                                palette.accent
                            } else {
                                palette.border
                            })
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if selected {
                                palette.accent
                            } else {
                                palette.text
                            })
                            .hover(|style| {
                                if selected {
                                    style.bg(palette.accent_soft)
                                } else {
                                    style.bg(palette.hover)
                                }
                            })
                            .child(Icon::new(IconName::Monitor).with_size(px(13.)).text_color(
                                if selected {
                                    palette.accent
                                } else {
                                    palette.muted
                                },
                            ))
                            .child(title)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.session.select_display(&this.state, &id);
                                cx.notify();
                            }))
                    }),
            )
            .into_any_element()
    }

    fn render_presets(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let presets = color_presets();
        let draft = self.session.draft.clone();
        div()
            .flex()
            .flex_wrap()
            .gap_3()
            .w_full()
            .min_w_0()
            .children(presets.into_iter().map(|(key, adjustments, color)| {
                let selected = adjustments == draft;
                div()
                    .id(SharedString::from(format!("preset-{key}")))
                    .flex_1()
                    .min_w(px(140.))
                    .p_3()
                    .rounded(px(14.))
                    .bg(if selected {
                        palette.card_alt
                    } else {
                        palette.card
                    })
                    .border_1()
                    .border_color(if selected {
                        palette.accent.opacity(0.65)
                    } else {
                        palette.border
                    })
                    .cursor_pointer()
                    .hover(move |style| {
                        style
                            .bg(palette.card_alt)
                            .border_color(palette.accent.opacity(0.5))
                    })
                    .whitespace_nowrap()
                    .child(div().h(px(5.)).w_full().rounded_full().bg(color).mb_3())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(if selected {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(palette.text)
                                    .child(t(lang, key).to_string()),
                            )
                            .when(selected, |el| {
                                el.child(
                                    Icon::new(IconName::Check)
                                        .with_size(px(14.))
                                        .text_color(palette.accent),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.session.set_draft(adjustments.clone());
                        this.preview_now(window, cx);
                        cx.notify();
                    }))
            }))
    }

    fn render_sliders(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let draft = &self.session.draft;
        grouped_card(
            palette,
            div()
                .flex()
                .flex_col()
                .child(slider_row(
                    t(lang, "color.brightness"),
                    format!("{:.0}%", draft.brightness * 100.0),
                    &self.sliders.brightness,
                    palette,
                    palette.fill,
                ))
                .child(hairline(palette))
                .child(slider_row(
                    t(lang, "color.contrast"),
                    format!("{:.0}%", draft.contrast * 100.0),
                    &self.sliders.contrast,
                    palette,
                    palette.fill,
                ))
                .child(hairline(palette))
                .child(slider_row(
                    t(lang, "color.gamma"),
                    format!("{:.2}", draft.gamma),
                    &self.sliders.gamma,
                    palette,
                    palette.fill,
                ))
                .child(hairline(palette))
                .child(slider_row(
                    t(lang, "color.vibrance"),
                    format!("{:.0}%", draft.vibrance),
                    &self.sliders.vibrance,
                    palette,
                    palette.fill,
                ))
                .child(hairline(palette))
                .child(slider_row(
                    t(lang, "color.hue"),
                    format_hue(draft.hue),
                    &self.sliders.hue,
                    palette,
                    palette.fill,
                ))
                .child(hairline(palette))
                .child(slider_row(
                    t(lang, "color.temperature"),
                    format!("{} K", draft.temperature),
                    &self.sliders.temperature,
                    palette,
                    temperature_fill(draft.temperature),
                ))
                .child(hairline(palette))
                .child(
                    div()
                        .px_4()
                        .pt_3()
                        .pb_1()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.muted)
                        .child(t(lang, "section.gain").to_uppercase()),
                )
                .child(slider_row(
                    t(lang, "color.gainR"),
                    format!("{:.0}%", draft.gain_r * 100.0),
                    &self.sliders.gain_r,
                    palette,
                    rgb(0xFF625A),
                ))
                .child(hairline(palette))
                .child(slider_row(
                    t(lang, "color.gainG"),
                    format!("{:.0}%", draft.gain_g * 100.0),
                    &self.sliders.gain_g,
                    palette,
                    rgb(0x30D158),
                ))
                .child(hairline(palette))
                .child(slider_row(
                    t(lang, "color.gainB"),
                    format!("{:.0}%", draft.gain_b * 100.0),
                    &self.sliders.gain_b,
                    palette,
                    rgb(0x5B9DFF),
                ))
                .child(hairline(palette))
                .child(
                    div()
                        .px_4()
                        .py_3()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .min_w_0()
                        .child(div().text_sm().min_w_0().child(t(lang, "color.perChannel")))
                        .child(pill_toggle(
                            "per-channel",
                            draft.per_channel_gamma,
                            palette,
                            cx.listener(|this, _, window, cx| {
                                let mut next = this.session.draft.clone();
                                next.per_channel_gamma = !next.per_channel_gamma;
                                this.session.set_draft(next);
                                this.preview_now(window, cx);
                                cx.notify();
                            }),
                        )),
                )
                .when(draft.per_channel_gamma, |el| {
                    el.child(hairline(palette))
                        .child(slider_row(
                            t(lang, "color.red"),
                            format!("{:.2}", draft.gamma_r),
                            &self.sliders.gamma_r,
                            palette,
                            rgb(0xFF625A),
                        ))
                        .child(hairline(palette))
                        .child(slider_row(
                            t(lang, "color.green"),
                            format!("{:.2}", draft.gamma_g),
                            &self.sliders.gamma_g,
                            palette,
                            rgb(0x30D158),
                        ))
                        .child(hairline(palette))
                        .child(slider_row(
                            t(lang, "color.blue"),
                            format!("{:.2}", draft.gamma_b),
                            &self.sliders.gamma_b,
                            palette,
                            rgb(0x5B9DFF),
                        ))
                }),
        )
    }

    fn discard_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = self.engine.end_preview() {
            window.push_notification(error_toast(self.lang(), &err), cx);
        }
        self.preview_dirty = false;
        self.session.discard(&self.state);
        self.refresh_from_engine();
        window.push_notification(t(self.lang(), "toast.discarded").to_string(), cx);
    }

    fn update_available(&self) -> Option<GithubUpdateCheck> {
        self.update
            .as_ref()
            .filter(|check| check.status == "available")
            .cloned()
    }

    fn show_update_popup(&self) -> bool {
        if self.downloading_update {
            return true;
        }
        let dismissed = self.dismissed_update_version.as_deref();
        if self.pending_installer.is_some() {
            let version = self
                .update
                .as_ref()
                .and_then(|check| check.latest_version.as_deref());
            return dismissed.is_none() || dismissed != version;
        }
        match self.update_available() {
            Some(check) => dismissed != check.latest_version.as_deref(),
            None => false,
        }
    }

    fn dismiss_update_popup(&mut self, cx: &mut Context<Self>) {
        let version = self
            .update
            .as_ref()
            .and_then(|check| check.latest_version.clone());
        self.dismissed_update_version = version;
        cx.notify();
    }

    fn render_update_popup(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let check = self
            .update_available()
            .unwrap_or_else(|| chromashift::updater::unavailable_check(APP_VERSION, "offline"));
        let version = check.latest_version.clone().unwrap_or_default();
        let downloading = self.downloading_update;
        let ready = self.pending_installer.is_some();
        let can_install = cfg!(windows)
            && check.checksum_url.is_some()
            && check
                .download_url
                .as_deref()
                .map(is_installer_url_allowed)
                .unwrap_or(false);
        let release_url = check
            .download_url
            .clone()
            .or(check.release_url.clone())
            .unwrap_or_default();

        let title = if downloading {
            t(lang, "updates.popupDownloadingTitle")
        } else if ready {
            t(lang, "updates.popupReadyTitle")
        } else {
            t(lang, "updates.popupTitle")
        };
        let body_text = if downloading {
            tf(
                lang,
                "updates.popupDownloadingBody",
                &[("version", version.clone())],
            )
        } else if ready {
            tf(lang, "updates.readyTitle", &[("version", version.clone())])
        } else {
            tf(
                lang,
                "updates.popupBody",
                &[
                    ("version", version.clone()),
                    ("current", APP_VERSION.into()),
                ],
            )
        };

        let leading: AnyElement = if downloading {
            Spinner::new()
                .with_size(px(22.))
                .color(palette.accent.into())
                .into_any_element()
        } else {
            div()
                .size(px(38.))
                .rounded(px(10.))
                .bg(palette.accent_soft)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(if ready {
                        IconName::RotateCcw
                    } else {
                        IconName::Download
                    })
                    .with_size(px(18.))
                    .text_color(palette.accent),
                )
                .into_any_element()
        };

        let footer: AnyElement = if downloading {
            div().into_any_element()
        } else if ready {
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("popup-update-later")
                        .ghost()
                        .label(t(lang, "updates.later"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dismiss_update_popup(cx);
                        })),
                )
                .child(
                    Button::new("popup-update-restart")
                        .primary()
                        .icon(IconName::RotateCcw)
                        .label(t(lang, "updates.restart"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.restart_to_apply_update(cx);
                        })),
                )
                .into_any_element()
        } else {
            let install_label = if can_install {
                t(lang, "updates.installNow")
            } else {
                t(lang, "updates.download")
            };
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("popup-update-later")
                        .ghost()
                        .label(t(lang, "updates.later"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dismiss_update_popup(cx);
                        })),
                )
                .child(
                    Button::new("popup-update-install")
                        .primary()
                        .icon(IconName::Download)
                        .label(install_label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if can_install {
                                this.start_update_install(cx);
                            } else if is_installer_url_allowed(&release_url) {
                                let _ = open_external_url(&release_url);
                                this.dismiss_update_popup(cx);
                            }
                        })),
                )
                .into_any_element()
        };

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .px_4()
            .bg(rgba(0x00000088))
            .occlude()
            .child(
                div()
                    .w_full()
                    .max_w(px(440.))
                    .p_5()
                    .rounded_xl()
                    .bg(palette.card)
                    .border_1()
                    .border_color(palette.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div().flex().items_start().gap_3().child(leading).child(
                            div()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(palette.text)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(palette.muted)
                                        .whitespace_normal()
                                        .child(body_text),
                                ),
                        ),
                    )
                    .when(!downloading && !ready, |el| {
                        el.when_some(check.notes.clone(), |el, notes| {
                            el.child(
                                div()
                                    .p_3()
                                    .rounded(px(10.))
                                    .bg(palette.track)
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(palette.muted)
                                            .child(t(lang, "updates.notesTitle")),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(palette.text)
                                            .whitespace_normal()
                                            .child(notes),
                                    ),
                            )
                        })
                    })
                    .when_some(self.update_error.clone(), |el, error| {
                        el.child(div().text_xs().text_color(palette.danger).child(error))
                    })
                    .child(footer),
            )
    }

    fn render_bypass_banner(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .w_full()
            .flex_shrink_0()
            .px_4()
            .py_3()
            .bg(palette.danger)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .min_w_0()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0xFFFFFF))
                    .whitespace_normal()
                    .child(t(lang, "bypass.banner")),
            )
            .child(
                Button::new("resume-bypass")
                    .small()
                    .icon(IconName::Play)
                    .label(t(lang, "bypass.resume"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        match this.engine.set_bypass(false) {
                            Ok(_) => {
                                this.refresh_from_engine();
                                window.push_notification(
                                    t(this.lang(), "toast.bypassOff").to_string(),
                                    cx,
                                );
                            }
                            Err(err) => {
                                window.push_notification(error_toast(this.lang(), &err), cx);
                            }
                        }
                        cx.notify();
                    })),
            )
    }

    fn render_pending(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let title = t(lang, "pending.title");
        let confirm_label = t(lang, "pending.confirm");
        div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .justify_center()
            .px_4()
            .pb_4()
            .pt_1()
            .child(
                div()
                    .max_w(px(560.))
                    .w_full()
                    .min_w_0()
                    .px_4()
                    .py_3()
                    .rounded_full()
                    .bg(palette.card)
                    .border_1()
                    .border_color(palette.border)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .min_w_0()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .flex_shrink_0()
                            .child(
                                Button::new("discard")
                                    .icon(IconName::Undo2)
                                    .label(t(lang, "pending.discard"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.discard_draft(window, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("confirm")
                                    .primary()
                                    .icon(IconName::Check)
                                    .label(confirm_label)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.confirm_draft(window, cx);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }

    fn render_safety(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let seconds = self
            .session
            .safety
            .as_ref()
            .map(|item| item.seconds_left)
            .unwrap_or(0);
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .px_4()
            .bg(rgba(0x00000088))
            .child(
                div()
                    .w_full()
                    .max_w(px(420.))
                    .p_5()
                    .rounded_xl()
                    .bg(palette.card)
                    .border_1()
                    .border_color(palette.border)
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t(lang, "safety.title")),
                    )
                    .child(
                        div()
                            .mt_2()
                            .text_sm()
                            .whitespace_normal()
                            .child(t(lang, "safety.body")),
                    )
                    .child(
                        div()
                            .mt_3()
                            .text_sm()
                            .font_features(tabular_nums())
                            .child(tf(
                                lang,
                                "safety.countdown",
                                &[("seconds", seconds.to_string())],
                            )),
                    )
                    .child(
                        div()
                            .mt_4()
                            .flex()
                            .flex_wrap()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("revert")
                                    .icon(IconName::RotateCcw)
                                    .label(t(lang, "safety.revert"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.revert_safety();
                                        window.push_notification(
                                            t(this.lang(), "toast.reverted").to_string(),
                                            cx,
                                        );
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("keep")
                                    .primary()
                                    .icon(IconName::Check)
                                    .label(t(lang, "safety.keep"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.session.keep_safety();
                                        window.push_notification(
                                            t(this.lang(), "toast.kept").to_string(),
                                            cx,
                                        );
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }

    fn begin_edit_profile(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(profile) = self.state.config.profile_by_id(id).cloned() else {
            return;
        };
        if self.editing_profile.is_some() {
            self.cancel_edit_profile(cx);
        }
        self.editing_profile = Some(id.to_string());
        self.edit_profile_accent = profile.accent.clone();
        self.edit_profile_adjustments = profile.adjustments.clone();
        self.edit_profile_name.update(cx, |state, cx| {
            state.set_value(profile.name.clone(), window, cx);
        });
        self.sync_profile_sliders(window, cx);
        cx.notify();
    }

    fn cancel_edit_profile(&mut self, cx: &mut Context<Self>) {
        if self.editing_profile.is_some() {
            let _ = self.engine.end_preview();
            self.preview_dirty = false;
            self.refresh_from_engine();
        }
        self.editing_profile = None;
        cx.notify();
    }

    fn save_profile_edit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.edit_profile_name.read(cx).value().trim().to_string();
        if name.is_empty() {
            window.push_notification(t(self.lang(), "profiles.nameRequired").to_string(), cx);
            return;
        }
        let _ = self.engine.end_preview();
        self.preview_dirty = false;
        let mut config = self.state.config.clone();
        let accent = self.edit_profile_accent.clone();
        let adjustments = self.edit_profile_adjustments.clone().clamped();
        let was_active = self.state.active_profile_id == id;
        rename_profile(&mut config.profiles, id, &name);
        if let Some(profile) = config.profiles.iter_mut().find(|item| item.id == id) {
            if !is_builtin_profile(profile) {
                if !accent.trim().is_empty() {
                    profile.accent = accent;
                }
                profile.adjustments = adjustments.clone();
            }
        }
        if self.persist(config) {
            if was_active {
                match self.engine.confirm_profile_color(
                    id,
                    adjustments,
                    self.state.applied_display_id.clone(),
                ) {
                    Ok(state) => {
                        self.state = state;
                        self.session.draft = self.state.applied_adjustments.clone();
                        self.session.draft_display_id = self.state.applied_display_id.clone();
                        window
                            .push_notification(t(self.lang(), "profiles.updated").to_string(), cx);
                    }
                    Err(err) => {
                        window.push_notification(error_toast(self.lang(), &err), cx);
                    }
                }
            } else {
                self.refresh_from_engine();
                window.push_notification(t(self.lang(), "profiles.updated").to_string(), cx);
            }
        } else {
            window.push_notification(t(self.lang(), "toast.error").to_string(), cx);
        }
        self.editing_profile = None;
        cx.notify();
    }

    fn render_profile_editor_controls(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let draft = self.edit_profile_adjustments.clone();
        let presets = color_presets();
        let red = rgb(0xFF625A);
        let green = rgb(0x30D158);
        let blue = rgb(0x5B9DFF);
        let slider_card = |child: AnyElement| {
            div()
                .flex_1()
                .min_w(px(280.))
                .rounded(px(12.))
                .bg(palette.canvas)
                .border_1()
                .border_color(palette.border)
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(child)
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.muted)
                    .child(t(lang, "profiles.colorConfig").to_uppercase()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(presets.into_iter().map(|(key, adjustments, color)| {
                        let selected = adjustments == self.edit_profile_adjustments;
                        let next = adjustments.clone();
                        div()
                            .id(SharedString::from(format!("profile-preset-{key}")))
                            .h(px(34.))
                            .px_3()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .bg(if selected {
                                palette.card_alt
                            } else {
                                palette.canvas
                            })
                            .border_1()
                            .border_color(if selected {
                                palette.accent.opacity(0.65)
                            } else {
                                palette.border
                            })
                            .hover(move |style| {
                                style
                                    .bg(palette.card_alt)
                                    .border_color(palette.accent.opacity(0.5))
                            })
                            .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(color))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(if selected {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(palette.text)
                                    .child(t(lang, key)),
                            )
                            .when(selected, |el| {
                                el.child(
                                    Icon::new(IconName::Check)
                                        .with_size(px(13.))
                                        .text_color(palette.accent),
                                )
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_edit_profile_adjustments(next.clone(), window, cx);
                                cx.notify();
                            }))
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_4()
                    .w_full()
                    .min_w_0()
                    .child(slider_card(
                        div()
                            .flex()
                            .flex_col()
                            .child(slider_row(
                                t(lang, "color.brightness"),
                                format!("{:.0}%", draft.brightness * 100.0),
                                &self.profile_sliders.brightness,
                                palette,
                                palette.fill,
                            ))
                            .child(hairline(palette))
                            .child(slider_row(
                                t(lang, "color.contrast"),
                                format!("{:.0}%", draft.contrast * 100.0),
                                &self.profile_sliders.contrast,
                                palette,
                                palette.fill,
                            ))
                            .child(hairline(palette))
                            .child(slider_row(
                                t(lang, "color.gamma"),
                                format!("{:.2}", draft.gamma),
                                &self.profile_sliders.gamma,
                                palette,
                                palette.fill,
                            ))
                            .child(hairline(palette))
                            .child(slider_row(
                                t(lang, "color.vibrance"),
                                format!("{:.0}%", draft.vibrance),
                                &self.profile_sliders.vibrance,
                                palette,
                                palette.fill,
                            ))
                            .child(hairline(palette))
                            .child(slider_row(
                                t(lang, "color.hue"),
                                format_hue(draft.hue),
                                &self.profile_sliders.hue,
                                palette,
                                palette.fill,
                            ))
                            .child(hairline(palette))
                            .child(slider_row(
                                t(lang, "color.temperature"),
                                format!("{} K", draft.temperature),
                                &self.profile_sliders.temperature,
                                palette,
                                temperature_fill(draft.temperature),
                            ))
                            .child(hairline(palette))
                            .child(
                                div()
                                    .px_4()
                                    .py_3()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .min_w_0()
                                            .child(t(lang, "color.perChannel")),
                                    )
                                    .child(pill_toggle(
                                        "profile-per-channel",
                                        draft.per_channel_gamma,
                                        palette,
                                        cx.listener(|this, _, window, cx| {
                                            let mut next = this.edit_profile_adjustments.clone();
                                            next.per_channel_gamma = !next.per_channel_gamma;
                                            this.set_edit_profile_adjustments(next, window, cx);
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .into_any_element(),
                    ))
                    .child(slider_card(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .px_4()
                                    .pt_3()
                                    .pb_1()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(palette.muted)
                                    .child(t(lang, "section.gain").to_uppercase()),
                            )
                            .child(slider_row(
                                t(lang, "color.gainR"),
                                format!("{:.0}%", draft.gain_r * 100.0),
                                &self.profile_sliders.gain_r,
                                palette,
                                red,
                            ))
                            .child(hairline(palette))
                            .child(slider_row(
                                t(lang, "color.gainG"),
                                format!("{:.0}%", draft.gain_g * 100.0),
                                &self.profile_sliders.gain_g,
                                palette,
                                green,
                            ))
                            .child(hairline(palette))
                            .child(slider_row(
                                t(lang, "color.gainB"),
                                format!("{:.0}%", draft.gain_b * 100.0),
                                &self.profile_sliders.gain_b,
                                palette,
                                blue,
                            ))
                            .when(draft.per_channel_gamma, |el| {
                                el.child(hairline(palette))
                                    .child(
                                        div()
                                            .px_4()
                                            .pt_3()
                                            .pb_1()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(palette.muted)
                                            .child(t(lang, "color.perChannel").to_uppercase()),
                                    )
                                    .child(slider_row(
                                        t(lang, "color.red"),
                                        format!("{:.2}", draft.gamma_r),
                                        &self.profile_sliders.gamma_r,
                                        palette,
                                        red,
                                    ))
                                    .child(hairline(palette))
                                    .child(slider_row(
                                        t(lang, "color.green"),
                                        format!("{:.2}", draft.gamma_g),
                                        &self.profile_sliders.gamma_g,
                                        palette,
                                        green,
                                    ))
                                    .child(hairline(palette))
                                    .child(slider_row(
                                        t(lang, "color.blue"),
                                        format!("{:.2}", draft.gamma_b),
                                        &self.profile_sliders.gamma_b,
                                        palette,
                                        blue,
                                    ))
                            })
                            .into_any_element(),
                    )),
            )
    }

    fn render_profiles(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active_id = self.state.active_profile_id.clone();
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .child(page_header(
                        t(lang, "profiles.title"),
                        t(lang, "profiles.subtitle"),
                        palette,
                    ))
                    .child(
                        div()
                            .h(px(30.))
                            .px_3()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
                            .bg(palette.track)
                            .border_1()
                            .border_color(palette.border)
                            .child(
                                Icon::new(IconName::Layers)
                                    .with_size(px(13.))
                                    .text_color(palette.muted),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .font_features(tabular_nums())
                                    .text_color(palette.muted)
                                    .child(self.state.config.profiles.len().to_string()),
                            ),
                    ),
            )
            .child(section_block(
                t(lang, "profiles.saveCurrent"),
                palette,
                grouped_card(
                    palette,
                    div()
                        .p_4()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(220.))
                                .child(Input::new(&self.profile_name).w_full()),
                        )
                        .child(
                            Button::new("save-profile")
                                .primary()
                                .icon(IconName::Save)
                                .label(t(lang, "profiles.save"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    if this.editing_profile.is_some() {
                                        this.cancel_edit_profile(cx);
                                    }
                                    let name = this.profile_name.read(cx).value().to_string();
                                    let created =
                                        create_custom_profile(&name, this.session.draft.clone());
                                    let created_id = created.id.clone();
                                    let created_name = created.name.clone();
                                    let mut config = this.state.config.clone();
                                    config.profiles.push(created);
                                    if this.persist(config) {
                                        this.profile_name.update(cx, |state, cx| {
                                            state.set_value("", window, cx);
                                        });
                                        let draft = this.session.draft.clone();
                                        let display_id = this.session.draft_display_id.clone();
                                        match this.engine.confirm_profile_color(
                                            &created_id,
                                            draft,
                                            display_id,
                                        ) {
                                            Ok(state) => {
                                                this.preview_dirty = false;
                                                this.state = state;
                                                this.session.draft =
                                                    this.state.applied_adjustments.clone();
                                                this.session.draft_display_id =
                                                    this.state.applied_display_id.clone();
                                                window.push_notification(
                                                    tf(
                                                        this.lang(),
                                                        "toast.profileCreated",
                                                        &[("name", created_name)],
                                                    ),
                                                    cx,
                                                );
                                            }
                                            Err(err) => {
                                                window.push_notification(
                                                    error_toast(this.lang(), &err),
                                                    cx,
                                                );
                                            }
                                        }
                                    } else {
                                        window.push_notification(
                                            t(this.lang(), "toast.error").to_string(),
                                            cx,
                                        );
                                    }
                                    cx.notify();
                                })),
                        ),
                ),
            ))
            .child(div().flex().flex_col().gap_3().w_full().min_w_0().children(
                self.state.config.profiles.iter().map(|profile| {
                    let id = profile.id.clone();
                    let builtin = is_builtin_profile(profile);
                    let active = active_id == id;
                    let name = localized_profile_name(&profile.id, &profile.name, lang);
                    let avatar_name = name.clone();
                    let accent = profile_accent(&profile.accent, palette.accent);
                    let body = div()
                        .px_4()
                        .py_3()
                        .flex()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .flex_1()
                                .min_w(px(180.))
                                .child(
                                    div()
                                        .w(px(36.))
                                        .h(px(36.))
                                        .rounded(px(10.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .flex_shrink_0()
                                        .bg(accent.opacity(0.16))
                                        .border_1()
                                        .border_color(accent.opacity(0.32))
                                        .child(
                                            Icon::new(IconName::Palette)
                                                .with_size(px(17.))
                                                .text_color(accent),
                                        ),
                                )
                                .child(
                                    div()
                                        .min_w(px(0.))
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .min_w(px(0.))
                                                .child(
                                                    div()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_sm()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(palette.text)
                                                        .child(avatar_name),
                                                )
                                                .when(active, |el| {
                                                    el.child(
                                                        div()
                                                            .h(px(20.))
                                                            .px_2()
                                                            .rounded_full()
                                                            .flex()
                                                            .items_center()
                                                            .flex_shrink_0()
                                                            .bg(palette.accent_soft)
                                                            .border_1()
                                                            .border_color(
                                                                palette.accent.opacity(0.35),
                                                            )
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(palette.accent)
                                                            .child(t(lang, "profiles.live")),
                                                    )
                                                }),
                                        )
                                        .child({
                                            let summary = if builtin {
                                                t(lang, "profiles.builtin")
                                            } else {
                                                tf(
                                                    lang,
                                                    "profiles.summary",
                                                    &[
                                                        (
                                                            "brightness",
                                                            format!(
                                                                "{:.0}",
                                                                profile.adjustments.brightness
                                                                    * 100.0
                                                            ),
                                                        ),
                                                        (
                                                            "temperature",
                                                            profile
                                                                .adjustments
                                                                .temperature
                                                                .to_string(),
                                                        ),
                                                    ],
                                                )
                                            };
                                            div()
                                                .text_xs()
                                                .font_features(tabular_nums())
                                                .text_color(palette.muted)
                                                .child(summary)
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new(SharedString::from(format!("apply-{id}")))
                                        .small()
                                        .ghost()
                                        .icon(if active {
                                            IconName::Check
                                        } else {
                                            IconName::Play
                                        })
                                        .label(t(lang, "profiles.activate"))
                                        .text_color(if active {
                                            palette.muted
                                        } else {
                                            palette.accent
                                        })
                                        .on_click(cx.listener({
                                            let id = id.clone();
                                            move |this, _, window, cx| {
                                                match this.engine.apply_profile(&id) {
                                                    Ok(_) => {
                                                        this.refresh_from_engine();
                                                        this.preview_dirty = false;
                                                        this.session.draft =
                                                            this.state.applied_adjustments.clone();
                                                        this.session.draft_display_id =
                                                            this.state.applied_display_id.clone();
                                                    }
                                                    Err(err) => {
                                                        window.push_notification(
                                                            error_toast(this.lang(), &err),
                                                            cx,
                                                        );
                                                    }
                                                }
                                                cx.notify();
                                            }
                                        })),
                                )
                                .when(!builtin, |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!("edit-{id}")))
                                            .small()
                                            .ghost()
                                            .icon(IconName::Pencil)
                                            .label(t(lang, "profiles.edit"))
                                            .on_click(cx.listener({
                                                let id = id.clone();
                                                move |this, _, window, cx| {
                                                    this.begin_edit_profile(&id, window, cx);
                                                }
                                            })),
                                    )
                                })
                                .child(
                                    Button::new(SharedString::from(format!("dup-{id}")))
                                        .small()
                                        .ghost()
                                        .icon(IconName::Copy)
                                        .label(t(lang, "profiles.duplicate"))
                                        .on_click(cx.listener({
                                            let id = id.clone();
                                            move |this, _, _, cx| {
                                                if let Some(profile) =
                                                    this.state.config.profile_by_id(&id).cloned()
                                                {
                                                    let copy_name = tf(
                                                        this.lang(),
                                                        "profiles.copyName",
                                                        &[("name", profile.name.clone())],
                                                    );
                                                    let mut config = this.state.config.clone();
                                                    config.profiles.push(duplicate_profile(
                                                        &profile, &copy_name,
                                                    ));
                                                    this.persist(config);
                                                }
                                                cx.notify();
                                            }
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("del-{id}")))
                                        .small()
                                        .ghost()
                                        .icon(IconName::Trash)
                                        .label(t(lang, "profiles.delete"))
                                        .disabled(builtin)
                                        .on_click(cx.listener({
                                            let id = id.clone();
                                            move |this, _, window, cx| {
                                                let mut config = this.state.config.clone();
                                                if delete_custom_profile(&mut config.profiles, &id)
                                                {
                                                    if this.editing_profile.as_deref()
                                                        == Some(id.as_str())
                                                    {
                                                        this.cancel_edit_profile(cx);
                                                    }
                                                    this.persist(config);
                                                    window.push_notification(
                                                        t(this.lang(), "toast.profileDeleted")
                                                            .to_string(),
                                                        cx,
                                                    );
                                                }
                                                cx.notify();
                                            }
                                        })),
                                ),
                        );
                    let editing = self.editing_profile.as_deref() == Some(id.as_str());
                    div()
                        .w_full()
                        .min_w_0()
                        .rounded(px(14.))
                        .bg(palette.card)
                        .border_1()
                        .border_color(if active {
                            palette.accent.opacity(0.5)
                        } else {
                            palette.border
                        })
                        .overflow_hidden()
                        .child(body)
                        .when(editing, |el| {
                            let swatches =
                                PROFILE_ACCENTS.iter().enumerate().map(|(index, hex)| {
                                    let hex = (*hex).to_string();
                                    let selected =
                                        self.edit_profile_accent.eq_ignore_ascii_case(&hex);
                                    let swatch = profile_accent(&hex, palette.accent);
                                    div()
                                        .id(SharedString::from(format!("edit-accent-{id}-{index}")))
                                        .w(px(24.))
                                        .h(px(24.))
                                        .rounded_full()
                                        .bg(swatch)
                                        .border_2()
                                        .border_color(if selected {
                                            palette.text
                                        } else {
                                            palette.border
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.edit_profile_accent = hex.clone();
                                            cx.notify();
                                        }))
                                        .into_any_element()
                                });
                            let save_id = id.clone();
                            let cancel_id = id.clone();
                            let editing_id = id.clone();
                            el.child(hairline(palette)).child(
                                div()
                                    .px_4()
                                    .py_4()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .child(div().text_xs().text_color(palette.muted).child(tf(
                                        lang,
                                        "profiles.editing",
                                        &[("name", name.clone())],
                                    )))
                                    .child(field_label(t(lang, "profiles.nameLabel"), palette))
                                    .child(Input::new(&self.edit_profile_name).w_full())
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1p5()
                                            .child(field_label(t(lang, "profiles.accent"), palette))
                                            .child(
                                                div().flex().flex_wrap().gap_2().children(swatches),
                                            ),
                                    )
                                    .child(self.render_profile_editor_controls(lang, palette, cx))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "save-edit-{editing_id}"
                                                )))
                                                .primary()
                                                .small()
                                                .icon(IconName::Save)
                                                .label(t(lang, "profiles.saveChanges"))
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.save_profile_edit(
                                                            &save_id, window, cx,
                                                        );
                                                    },
                                                )),
                                            )
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "cancel-edit-{cancel_id}"
                                                )))
                                                .small()
                                                .ghost()
                                                .label(t(lang, "profiles.cancel"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.cancel_edit_profile(cx);
                                                })),
                                            ),
                                    ),
                            )
                        })
                }),
            ))
    }

    fn cancel_hotkey_capture(&mut self, cx: &mut Context<Self>) {
        self.recording_hotkey = None;
        self.hotkeys.end_capture();
        cx.notify();
    }

    fn begin_hotkey_recording(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.recording_hotkey = Some(id.clone());
        self.hotkeys.begin_capture();
        window.focus(&self.focus_handle, cx);
        #[cfg(windows)]
        self.spawn_hook_capture_poll(id, window, cx);
        cx.notify();
    }

    #[cfg(windows)]
    fn spawn_hook_capture_poll(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(25))
                .await;
            let done = cx
                .update(|window, app_cx| {
                    let Some(this) = this.upgrade() else {
                        return true;
                    };
                    this.update(app_cx, |app, cx| {
                        if app.recording_hotkey.as_deref() != Some(id.as_str()) {
                            return true;
                        }
                        match app.hotkeys.take_capture() {
                            Some(HotkeyCaptureEvent::Cancel) => {
                                app.cancel_hotkey_capture(cx);
                                true
                            }
                            Some(HotkeyCaptureEvent::Key { modifiers, key }) => {
                                let Some(accelerator) = format_accelerator(
                                    modifiers.control,
                                    modifiers.alt,
                                    modifiers.shift,
                                    modifiers.platform,
                                    &key,
                                ) else {
                                    app.hotkeys.begin_capture();
                                    return false;
                                };
                                app.apply_recorded_hotkey(&id, accelerator, window, cx)
                            }
                            None => false,
                        }
                    })
                })
                .unwrap_or(true);
            if done {
                break;
            }
        })
        .detach();
    }

    #[cfg(not(windows))]
    fn capture_hotkey(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(binding_id) = self.recording_hotkey.clone() else {
            return;
        };
        let key = event.keystroke.key.as_str();
        if key.eq_ignore_ascii_case("escape") {
            self.cancel_hotkey_capture(cx);
            return;
        }
        let mods = event.keystroke.modifiers;
        if let Some(accelerator) =
            format_accelerator(mods.control, mods.alt, mods.shift, mods.platform, key)
        {
            self.apply_recorded_hotkey(&binding_id, accelerator, window, cx);
        }
    }

    /// On Windows the low-level hook captures keys by virtual-key code, so
    /// layout-specific characters still map to the physical key. GPUI only
    /// needs to handle Esc immediately.
    #[cfg(windows)]
    fn capture_hotkey(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.recording_hotkey.is_none() {
            return;
        }
        if event.keystroke.key.eq_ignore_ascii_case("escape") {
            self.cancel_hotkey_capture(cx);
        }
    }

    fn capture_hotkey_mouse(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(binding_id) = self.recording_hotkey.clone() else {
            return;
        };
        let key = match event.button {
            MouseButton::Left => "MouseLeft",
            MouseButton::Right => "MouseRight",
            MouseButton::Middle => "MouseMiddle",
            MouseButton::Navigate(NavigationDirection::Back) => "MouseBack",
            MouseButton::Navigate(NavigationDirection::Forward) => "MouseForward",
        };
        let mods = event.modifiers;
        if let Some(accelerator) =
            format_accelerator(mods.control, mods.alt, mods.shift, mods.platform, key)
        {
            self.apply_recorded_hotkey(&binding_id, accelerator, window, cx);
        }
    }

    /// Returns true when recording finished (saved or errored), false when the
    /// recording stays active because the combination is a duplicate.
    fn apply_recorded_hotkey(
        &mut self,
        binding_id: &str,
        accelerator: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let duplicate = self.state.config.hotkeys.iter().any(|binding| {
            binding.id != binding_id && binding.accelerator.eq_ignore_ascii_case(&accelerator)
        });
        if duplicate {
            window.push_notification(t(self.lang(), "hotkeys.duplicate").to_string(), cx);
            self.hotkeys.begin_capture();
            cx.notify();
            return false;
        }
        let mut config = self.state.config.clone();
        if let Some(binding) = config
            .hotkeys
            .iter_mut()
            .find(|binding| binding.id == binding_id)
        {
            binding.accelerator = accelerator;
            binding.enabled = true;
        }
        if self.persist(config) {
            window.push_notification(t(self.lang(), "hotkeys.saved").to_string(), cx);
        } else {
            window.push_notification(t(self.lang(), "toast.error").to_string(), cx);
        }
        self.recording_hotkey = None;
        self.hotkeys.end_capture();
        cx.notify();
        true
    }

    fn add_hotkey(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = format!("hk-{}", uuid::Uuid::new_v4());
        let action = hotkey_action_choices(self.lang(), &self.state.config.profiles)
            .into_iter()
            .map(|(action, _, _)| action)
            .find(|candidate| {
                !self
                    .state
                    .config
                    .hotkeys
                    .iter()
                    .any(|binding| &binding.action == candidate)
            })
            .unwrap_or(HotkeyAction::ResetDefault);
        let mut config = self.state.config.clone();
        config.hotkeys.push(HotkeyBinding {
            id: id.clone(),
            accelerator: String::new(),
            action,
            enabled: true,
        });
        if !self.persist(config) {
            window.push_notification(t(self.lang(), "toast.error").to_string(), cx);
        }
        self.begin_hotkey_recording(id, window, cx);
    }

    fn remove_hotkey(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut config = self.state.config.clone();
        let before = config.hotkeys.len();
        config.hotkeys.retain(|binding| binding.id != id);
        if config.hotkeys.len() == before {
            return;
        }
        if self.recording_hotkey.as_deref() == Some(id) {
            self.recording_hotkey = None;
            self.hotkeys.end_capture();
        }
        if !self.persist(config) {
            window.push_notification(t(self.lang(), "toast.error").to_string(), cx);
        }
        cx.notify();
    }

    fn set_hotkey_action(&mut self, id: &str, action: HotkeyAction, cx: &mut Context<Self>) {
        let mut config = self.state.config.clone();
        if let Some(binding) = config.hotkeys.iter_mut().find(|item| item.id == id) {
            if binding.action == action {
                return;
            }
            binding.action = action;
        } else {
            return;
        }
        let _ = self.persist(config);
        cx.notify();
    }

    fn set_hotkey_enabled(
        &mut self,
        id: &str,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut config = self.state.config.clone();
        if let Some(binding) = config.hotkeys.iter_mut().find(|item| item.id == id) {
            binding.enabled = enabled;
        } else {
            return;
        }
        if !self.persist(config) {
            window.push_notification(t(self.lang(), "toast.error").to_string(), cx);
        }
        cx.notify();
    }

    fn render_keys(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let app = cx.weak_entity();
        let bindings = self.state.config.hotkeys.clone();
        let actions = hotkey_action_choices(lang, &self.state.config.profiles);
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .child(page_header(
                        t(lang, "hotkeys.title"),
                        t(lang, "hotkeys.subtitle"),
                        palette,
                    ))
                    .child(
                        Button::new("add-hotkey")
                            .primary()
                            .icon(IconName::Plus)
                            .h(px(38.))
                            .px_4()
                            .rounded(px(10.))
                            .label(t(lang, "hotkeys.add"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.add_hotkey(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .px_4()
                    .py_3()
                    .rounded(px(10.))
                    .flex()
                    .items_center()
                    .gap_3()
                    .bg(palette.card)
                    .border_1()
                    .border_color(palette.border)
                    .child(
                        Icon::new(IconName::Info)
                            .with_size(px(17.))
                            .text_color(palette.accent),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(palette.muted)
                            .whitespace_normal()
                            .child(t(lang, "hotkeys.disabledBanner")),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .rounded(px(14.))
                    .bg(palette.card)
                    .border_1()
                    .border_color(palette.border)
                    .overflow_hidden()
                    .when(bindings.is_empty(), |el| {
                        el.child(
                            div()
                                .w_full()
                                .px_6()
                                .py_8()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .w(px(46.))
                                        .h(px(46.))
                                        .rounded(px(12.))
                                        .bg(palette.track)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            Icon::new(IconName::Keyboard)
                                                .with_size(px(22.))
                                                .text_color(palette.muted),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(t(lang, "hotkeys.emptyTitle")),
                                )
                                .child(
                                    div()
                                        .max_w(px(360.))
                                        .text_xs()
                                        .text_color(palette.muted)
                                        .whitespace_normal()
                                        .text_center()
                                        .child(t(lang, "hotkeys.emptyBody")),
                                ),
                        )
                    })
                    .children(bindings.iter().enumerate().flat_map(|(index, binding)| {
                        let mut elements: Vec<AnyElement> = Vec::new();
                        if index > 0 {
                            elements.push(
                                div()
                                    .w_full()
                                    .h(px(1.))
                                    .bg(palette.hairline)
                                    .into_any_element(),
                            );
                        }
                        elements.push(
                            self.render_hotkey_row(
                                lang,
                                palette,
                                binding,
                                actions.clone(),
                                app.clone(),
                                cx,
                            )
                            .into_any_element(),
                        );
                        elements
                    })),
            )
    }

    fn render_hotkey_row(
        &self,
        lang: AppLanguage,
        palette: Palette,
        binding: &HotkeyBinding,
        actions: Vec<(HotkeyAction, String, String)>,
        app: WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = binding.id.clone();
        let recording = self.recording_hotkey.as_deref() == Some(id.as_str());
        let current_action = binding.action.clone();
        let action_label = hotkey_action_label(&binding.action, lang, &self.state);
        let action_hint = hotkey_action_hint(&binding.action, lang, &self.state);
        let actions_for_menu = actions;
        let app_for_menu = app;
        let id_for_menu = id.clone();
        let trigger = Popover::new(SharedString::from(format!("hotkey-action-menu-{id}")))
            .anchor(Anchor::TopLeft)
            .offset(px(4.))
            .appearance(false)
            .overlay_closable(true)
            .trigger_style(StyleRefinement::default().w_full())
            .trigger(HotkeySelectTrigger {
                id: SharedString::from(format!("hk-action-{id}")),
                label: action_label,
                palette,
                is_open: false,
            })
            .content(move |_state, _window, cx| {
                let current_action = current_action.clone();
                let binding_id = id_for_menu.clone();
                let actions = actions_for_menu.clone();
                let app = app_for_menu.clone();
                div()
                    .w(px(300.))
                    .p_1()
                    .rounded(px(10.))
                    .bg(palette.sidebar)
                    .border_1()
                    .border_color(palette.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .children(actions.into_iter().map(move |(action, label, hint)| {
                        let selected = action == current_action;
                        let action_for_click = action.clone();
                        let binding_for_click = binding_id.clone();
                        let app = app.clone();
                        let action_key = hotkey_action_key(&action);
                        div()
                            .id(SharedString::from(format!(
                                "hk-opt-{}-{action_key}",
                                binding_id
                            )))
                            .px_3()
                            .py_2()
                            .rounded(px(7.))
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .cursor_pointer()
                            .when(selected, |el| el.bg(palette.accent_soft))
                            .hover(move |style| {
                                if selected {
                                    style.bg(palette.accent_soft)
                                } else {
                                    style.bg(palette.hover)
                                }
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_sm()
                                            .font_weight(if selected {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if selected {
                                                palette.accent
                                            } else {
                                                palette.text
                                            })
                                            .child(label),
                                    )
                                    .when(selected, |el| {
                                        el.child(
                                            Icon::new(IconName::Check)
                                                .with_size(px(14.))
                                                .text_color(palette.accent),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(palette.muted)
                                    .whitespace_normal()
                                    .child(hint),
                            )
                            .on_click(cx.listener(
                                move |popover: &mut PopoverState, _, window, cx| {
                                    let _ = app.update(cx, |this, cx| {
                                        this.set_hotkey_action(
                                            &binding_for_click,
                                            action_for_click.clone(),
                                            cx,
                                        );
                                    });
                                    popover.dismiss(window, cx);
                                },
                            ))
                    }))
            });

        let keybind_box = {
            let record_id = SharedString::from(format!("hk-record-{id}"));
            let start_id = SharedString::from(format!("hk-start-{id}"));
            let stop_id = SharedString::from(format!("hk-stop-{id}"));
            let display = if binding.accelerator.trim().is_empty() {
                div()
                    .text_xs()
                    .text_color(palette.muted)
                    .whitespace_nowrap()
                    .child(t(lang, "hotkeys.none"))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .min_w_0()
                    .overflow_hidden()
                    .children(
                        keycap_labels(&binding.accelerator)
                            .into_iter()
                            .enumerate()
                            .flat_map(|(index, label)| {
                                let mut parts = Vec::new();
                                if index > 0 {
                                    parts.push(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .text_color(palette.muted)
                                            .child("+")
                                            .into_any_element(),
                                    );
                                }
                                parts.push(keycap(label, palette));
                                parts
                            }),
                    )
                    .into_any_element()
            };
            let action_label = if binding.accelerator.trim().is_empty() {
                t(lang, "hotkeys.record")
            } else {
                t(lang, "hotkeys.edit")
            };
            div()
                .id(record_id)
                .w_full()
                .h(px(38.))
                .px_1p5()
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .bg(palette.canvas)
                .border_1()
                .border_color(if recording {
                    palette.accent
                } else {
                    palette.border
                })
                .when(recording, |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(
                                div()
                                    .w(px(7.))
                                    .h(px(7.))
                                    .rounded_full()
                                    .flex_shrink_0()
                                    .bg(palette.accent),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(palette.accent)
                                    .child(t(lang, "hotkeys.recording")),
                            ),
                    )
                    .child(chip_button_press(
                        stop_id,
                        t(lang, "hotkeys.stop"),
                        palette,
                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            this.recording_hotkey = None;
                            this.hotkeys.end_capture();
                            cx.stop_propagation();
                            cx.notify();
                        }),
                        cx.listener(|this, _, _, cx| {
                            this.recording_hotkey = None;
                            this.hotkeys.end_capture();
                            cx.notify();
                        }),
                    ))
                })
                .when(!recording, |el| {
                    let record_id = binding.id.clone();
                    el.child(display).child(chip_button(
                        start_id,
                        action_label,
                        palette,
                        cx.listener(move |this, _, window, cx| {
                            this.begin_hotkey_recording(record_id.clone(), window, cx);
                        }),
                    ))
                })
        };

        let enabled_id = SharedString::from(format!("hk-enabled-{id}"));
        let delete_id = SharedString::from(format!("hk-del-{id}"));
        let delete_binding = id.clone();
        let enabled_binding = id.clone();
        div()
            .w_full()
            .px_5()
            .py_4()
            .flex()
            .items_start()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .flex_1()
                    .min_w(px(200.))
                    .child(field_label(t(lang, "hotkeys.actionLabel"), palette))
                    .child(trigger)
                    .child(
                        div()
                            .text_xs()
                            .text_color(palette.muted)
                            .whitespace_normal()
                            .child(action_hint),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .flex_1()
                    .min_w(px(230.))
                    .child(field_label(t(lang, "hotkeys.keybindLabel"), palette))
                    .child(keybind_box)
                    .when(recording, |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(palette.muted)
                                .whitespace_normal()
                                .child(t(lang, "hotkeys.recordingHint")),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .pt(px(24.))
                    .flex_shrink_0()
                    .child(
                        div()
                            .id(delete_id)
                            .w(px(32.))
                            .h(px(32.))
                            .rounded(px(8.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_color(palette.muted)
                            .hover(|style| {
                                style
                                    .bg(palette.danger.opacity(0.16))
                                    .text_color(palette.danger)
                            })
                            .child(Icon::new(IconName::Trash).with_size(px(16.)))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.remove_hotkey(&delete_binding, window, cx);
                            })),
                    )
                    .child(
                        Switch::new(enabled_id)
                            .checked(binding.enabled)
                            .large()
                            .accessibility_label(t(lang, "hotkeys.enabled"))
                            .on_change(cx.listener(move |this, checked: &bool, window, cx| {
                                this.set_hotkey_enabled(&enabled_binding, *checked, window, cx);
                            })),
                    ),
            )
    }

    fn render_settings(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let settings = self.state.config.settings.clone();
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .child(page_header(
                        t(lang, "settings.title"),
                        t(lang, "settings.subtitle"),
                        palette,
                    ))
                    .child(
                        div()
                            .h(px(32.))
                            .px_3()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
                            .bg(palette.card)
                            .border_1()
                            .border_color(palette.border)
                            .child(app_logo(18.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .font_features(tabular_nums())
                                    .text_color(palette.muted)
                                    .whitespace_nowrap()
                                    .child(format!(
                                        "{} · {}",
                                        t(lang, "app.name"),
                                        tf(lang, "app.version", &[("version", APP_VERSION.into())],)
                                    )),
                            ),
                    ),
            )
            .child(section_block(
                t(lang, "section.appearance"),
                palette,
                grouped_card(
                    palette,
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .px_4()
                                .py_3()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(div().text_sm().child(t(lang, "section.language")))
                                .child(self.segmented_language(lang, palette, cx)),
                        )
                        .child(hairline(palette))
                        .child(
                            div()
                                .px_4()
                                .py_3()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(div().text_sm().child(t(lang, "settings.appearance")))
                                .child(
                                    segmented_track(palette)
                                        .child(segment_button(
                                            "theme-dark",
                                            t(lang, "settings.dark"),
                                            settings.theme == AppTheme::Dark,
                                            palette,
                                            cx.listener(|this: &mut ChromaApp, _, window, cx| {
                                                this.update_settings(window, cx, |settings| {
                                                    settings.theme = AppTheme::Dark;
                                                });
                                            }),
                                        ))
                                        .child(segment_button(
                                            "theme-light",
                                            t(lang, "settings.light"),
                                            settings.theme == AppTheme::Light,
                                            palette,
                                            cx.listener(|this: &mut ChromaApp, _, window, cx| {
                                                this.update_settings(window, cx, |settings| {
                                                    settings.theme = AppTheme::Light;
                                                });
                                            }),
                                        )),
                                ),
                        ),
                ),
            ))
            .child(section_block(
                t(lang, "section.behavior"),
                palette,
                grouped_card(
                    palette,
                    div()
                        .flex()
                        .flex_col()
                        .child(toggle_row(
                            t(lang, "settings.startTitle"),
                            t(lang, "settings.startBody"),
                            "start-win",
                            settings.start_with_windows,
                            palette,
                            cx,
                            |this, checked, window, cx| {
                                this.update_settings(window, cx, |settings| {
                                    settings.start_with_windows = checked;
                                });
                            },
                        ))
                        .child(hairline(palette))
                        .child(toggle_row(
                            t(lang, "settings.trayTitle"),
                            t(lang, "settings.trayBody"),
                            "min-tray",
                            settings.minimize_to_tray,
                            palette,
                            cx,
                            |this, checked, window, cx| {
                                this.update_settings(window, cx, |settings| {
                                    settings.minimize_to_tray = checked;
                                });
                            },
                        ))
                        .child(hairline(palette))
                        .child(toggle_row(
                            t(lang, "settings.autoUpdateTitle"),
                            t(lang, "settings.autoUpdateBody"),
                            "auto-update",
                            settings.auto_update,
                            palette,
                            cx,
                            |this, checked, window, cx| {
                                this.update_settings(window, cx, |settings| {
                                    settings.auto_update = checked;
                                });
                            },
                        ))
                        .child(hairline(palette))
                        .child(toggle_row(
                            t(lang, "settings.restoreTitle"),
                            t(lang, "settings.restoreBody"),
                            "restore",
                            settings.restore_on_exit,
                            palette,
                            cx,
                            |this, checked, window, cx| {
                                this.update_settings(window, cx, |settings| {
                                    settings.restore_on_exit = checked;
                                });
                            },
                        )),
                ),
            ))
            .child(section_block(
                t(lang, "settings.resetTitle"),
                palette,
                grouped_card(
                    palette,
                    div()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .text_color(palette.muted)
                                .whitespace_normal()
                                .child(t(lang, "settings.resetBody")),
                        )
                        .child(
                            Button::new("reset-settings")
                                .icon(IconName::RotateCcw)
                                .label(t(lang, "settings.reset"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let mut config = this.state.config.clone();
                                    let language_defaults =
                                        chromashift::models::Settings::default();
                                    config.settings.language = language_defaults.language;
                                    config.settings.theme = language_defaults.theme;
                                    config.settings.start_with_windows =
                                        language_defaults.start_with_windows;
                                    config.settings.minimize_to_tray =
                                        language_defaults.minimize_to_tray;
                                    config.settings.restore_on_exit =
                                        language_defaults.restore_on_exit;
                                    config.settings.auto_update = language_defaults.auto_update;
                                    config.settings.auto_switch = false;
                                    if this.persist(config) {
                                        this.sync_theme(cx);
                                        window.push_notification(
                                            t(this.lang(), "toast.settingsReset").to_string(),
                                            cx,
                                        );
                                    } else {
                                        window.push_notification(
                                            t(this.lang(), "toast.error").to_string(),
                                            cx,
                                        );
                                    }
                                    cx.notify();
                                })),
                        ),
                ),
            ))
            .child(section_block(
                t(lang, "section.backup"),
                palette,
                grouped_card(
                    palette,
                    div()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .text_color(palette.muted)
                                .whitespace_normal()
                                .child(t(lang, "backup.body")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    Button::new("export")
                                        .icon(IconName::Download)
                                        .label(t(lang, "backup.export"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            if let Ok(json) = export_backup(&this.engine.config()) {
                                                if let Some(path) = rfd::FileDialog::new()
                                                    .set_file_name("chromashift-backup.json")
                                                    .save_file()
                                                {
                                                    let _ = std::fs::write(path, json);
                                                    window.push_notification(
                                                        t(this.lang(), "backup.exported")
                                                            .to_string(),
                                                        cx,
                                                    );
                                                }
                                            }
                                        })),
                                )
                                .child(
                                    Button::new("import")
                                        .icon(IconName::Upload)
                                        .label(t(lang, "backup.import"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            if let Some(path) = rfd::FileDialog::new().pick_file() {
                                                match std::fs::read_to_string(path)
                                                    .ok()
                                                    .and_then(|raw| parse_backup(&raw).ok())
                                                {
                                                    Some(config) => {
                                                        if this.persist(config) {
                                                            this.refresh_from_engine();
                                                            this.sync_theme(cx);
                                                            window.push_notification(
                                                                t(this.lang(), "backup.imported")
                                                                    .to_string(),
                                                                cx,
                                                            );
                                                        } else {
                                                            window.push_notification(
                                                                t(this.lang(), "toast.error")
                                                                    .to_string(),
                                                                cx,
                                                            );
                                                        }
                                                        cx.notify();
                                                    }
                                                    None => {
                                                        window.push_notification(
                                                            t(this.lang(), "backup.invalid")
                                                                .to_string(),
                                                            cx,
                                                        );
                                                    }
                                                }
                                            }
                                        })),
                                ),
                        ),
                ),
            ))
            .child(section_block(
                t(lang, "section.updates"),
                palette,
                grouped_card(palette, {
                    let status = self.update.clone();
                    let update_ready = self.pending_installer.is_some();
                    div()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_sm().text_color(palette.muted).child(tf(
                            lang,
                            "updates.body",
                            &[("version", APP_VERSION.into())],
                        )))
                        .child(
                            Button::new("check-updates")
                                .icon(IconName::RefreshCw)
                                .label(if self.checking_update {
                                    t(lang, "updates.checking")
                                } else {
                                    t(lang, "updates.check")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.check_updates(cx);
                                })),
                        )
                        .when(self.downloading_update, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(Spinner::new().small().color(palette.accent.into()))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(palette.text)
                                            .child(t(lang, "updates.installing")),
                                    ),
                            )
                        })
                        .when_some(self.pending_installer.clone(), |el, _| {
                            let version = self
                                .update
                                .as_ref()
                                .and_then(|check| check.latest_version.clone())
                                .unwrap_or_default();
                            el.child(
                                div()
                                    .p_3()
                                    .rounded(px(10.))
                                    .bg(palette.track)
                                    .flex()
                                    .flex_col()
                                    .items_start()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(palette.text)
                                            .whitespace_normal()
                                            .child(tf(
                                                lang,
                                                "updates.readyTitle",
                                                &[("version", version)],
                                            )),
                                    )
                                    .child(
                                        Button::new("restart-update")
                                            .primary()
                                            .icon(IconName::RotateCcw)
                                            .label(t(lang, "updates.restart"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.restart_to_apply_update(cx);
                                            })),
                                    ),
                            )
                        })
                        .when_some(status, |el, check| {
                            if check.status == "available"
                                && !self.downloading_update
                                && !update_ready
                            {
                                let can_install = cfg!(windows)
                                    && check
                                        .download_url
                                        .as_deref()
                                        .map(is_installer_url_allowed)
                                        .unwrap_or(false);
                                let label = if can_install {
                                    t(lang, "updates.install")
                                } else {
                                    t(lang, "updates.download")
                                };
                                el.child(tf(
                                    lang,
                                    "updates.availableTitle",
                                    &[
                                        (
                                            "version",
                                            check.latest_version.clone().unwrap_or_default(),
                                        ),
                                        ("current", APP_VERSION.into()),
                                    ],
                                ))
                                .when_some(check.notes.clone(), |el, notes| {
                                    el.child(
                                        div()
                                            .p_3()
                                            .rounded(px(10.))
                                            .bg(palette.track)
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(palette.muted)
                                                    .child(t(lang, "updates.notesTitle")),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(palette.text)
                                                    .whitespace_normal()
                                                    .child(notes),
                                            ),
                                    )
                                })
                                .when(can_install, |el| {
                                    el.child(
                                        Button::new("install-update")
                                            .primary()
                                            .icon(IconName::Download)
                                            .label(label.clone())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.start_update_install(cx);
                                            })),
                                    )
                                })
                                .when(!can_install, |el| {
                                    let url =
                                        check.download_url.clone().or(check.release_url.clone());
                                    el.child(
                                        Button::new("download-update")
                                            .primary()
                                            .icon(IconName::Download)
                                            .label(label)
                                            .on_click(move |_, _, _| {
                                                if let Some(url) = url.as_deref() {
                                                    let _ = open_external_url(url);
                                                }
                                            }),
                                    )
                                })
                            } else if check.status == "current" {
                                el.child(tf(
                                    lang,
                                    "updates.upToDate",
                                    &[("version", APP_VERSION.into())],
                                ))
                            } else if check.status == "available" {
                                el
                            } else {
                                el.child(t(lang, "updates.unavailable"))
                            }
                        })
                        .when_some(self.update_error.clone(), |el, error| {
                            el.child(div().text_xs().text_color(palette.muted).child(error))
                        })
                }),
            ))
            .child(section_block(
                t(lang, "section.system"),
                palette,
                grouped_card(
                    palette,
                    div()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(info_row(
                            t(lang, "backend.platform"),
                            self.state.backend.platform.clone(),
                            palette,
                        ))
                        .child(div().h(px(1.)).bg(palette.hairline))
                        .child(info_row(
                            t(lang, "backend.gamma"),
                            if self.state.backend.gamma_available {
                                t(lang, "backend.ready")
                            } else {
                                t(lang, "backend.unavailable")
                            },
                            palette,
                        ))
                        .child(div().h(px(1.)).bg(palette.hairline))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(palette.muted)
                                        .child(t(lang, "backend.color")),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(palette.text)
                                        .whitespace_normal()
                                        .child(self.state.backend.gamma_detail.clone()),
                                ),
                        )
                        .when_some(self.state.last_error.clone(), |el, err| {
                            el.child(
                                div()
                                    .text_sm()
                                    .whitespace_normal()
                                    .text_color(palette.danger)
                                    .child(format!("{}: {err}", t(lang, "backend.lastError"))),
                            )
                        }),
                ),
            ))
    }
}

fn color_presets() -> [(&'static str, ColorAdjustments, Rgba); 4] {
    [
        ("preset.neutral", ColorAdjustments::default(), rgb(0x8E8E93)),
        (
            "preset.night",
            ColorAdjustments {
                brightness: 0.86,
                temperature: 4200,
                vibrance: 8.0,
                ..ColorAdjustments::default()
            },
            rgb(0xFF9F0A),
        ),
        (
            "preset.gaming",
            ColorAdjustments {
                contrast: 1.12,
                gamma: 1.05,
                vibrance: 70.0,
                ..ColorAdjustments::default()
            },
            rgb(0x30D158),
        ),
        (
            "preset.cinema",
            ColorAdjustments {
                contrast: 1.08,
                temperature: 5600,
                vibrance: 42.0,
                ..ColorAdjustments::default()
            },
            rgb(0xBF5AF2),
        ),
    ]
}

fn format_hue(degrees: f32) -> String {
    let rounded = degrees.round() as i32;
    if rounded == 0 {
        "0°".to_string()
    } else {
        format!("{rounded:+}°")
    }
}

fn temperature_fill(kelvin: u32) -> Rgba {
    let t = ((kelvin.saturating_sub(1000)) as f32 / 9000.0).clamp(0.0, 1.0);
    let warm = rgb(0xFF9F0A);
    let cool = rgb(0x64D2FF);
    Rgba {
        r: warm.r + (cool.r - warm.r) * t,
        g: warm.g + (cool.g - warm.g) * t,
        b: warm.b + (cool.b - warm.b) * t,
        a: 1.0,
    }
}

fn tabular_nums() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]))
}

fn info_row(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    palette: Palette,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .min_w_0()
        .child(
            div()
                .text_sm()
                .text_color(palette.muted)
                .flex_shrink_0()
                .child(label.into()),
        )
        .child(
            div()
                .min_w_0()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .font_features(tabular_nums())
                .text_color(palette.text)
                .child(value.into()),
        )
}

fn grouped_card(palette: Palette, child: impl IntoElement) -> impl IntoElement {
    div()
        .w_full()
        .min_w_0()
        .rounded(px(16.))
        .bg(palette.card)
        .border_1()
        .border_color(palette.border)
        .overflow_hidden()
        .child(child)
}

fn section_block(
    label: impl Into<SharedString>,
    palette: Palette,
    child: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .w_full()
        .min_w_0()
        .child(
            div()
                .px_1()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.muted)
                .child(label.into().to_uppercase()),
        )
        .child(child)
}

fn hairline(palette: Palette) -> impl IntoElement {
    div().mx_4().h(px(1.)).bg(palette.hairline)
}

fn slider_row(
    label: impl Into<SharedString>,
    value: String,
    state: &Entity<SliderState>,
    palette: Palette,
    fill: Rgba,
) -> impl IntoElement {
    div()
        .px_4()
        .py_3()
        .flex()
        .flex_col()
        .gap_2()
        .min_w_0()
        .w_full()
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .gap_3()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .text_color(palette.text)
                        .min_w_0()
                        .child(label.into()),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .font_features(tabular_nums())
                        .text_color(palette.text)
                        .flex_shrink_0()
                        .child(value),
                ),
        )
        .child(
            Slider::new(state)
                .w_full()
                .bg(fill)
                .text_color(palette.thumb),
        )
}

fn toggle_row(
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
    id: &'static str,
    checked: bool,
    palette: Palette,
    cx: &mut Context<ChromaApp>,
    on_change: impl Fn(&mut ChromaApp, bool, &mut Window, &mut Context<ChromaApp>) + 'static,
) -> impl IntoElement {
    let title: SharedString = title.into();
    let body: SharedString = body.into();
    let label = title.clone();
    div()
        .px_4()
        .py_3()
        .flex()
        .justify_between()
        .items_center()
        .gap_3()
        .min_w_0()
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
                .child(
                    div()
                        .text_xs()
                        .text_color(palette.muted)
                        .whitespace_normal()
                        .child(body),
                ),
        )
        .child(
            Switch::new(id)
                .checked(checked)
                .large()
                .color(palette.accent)
                .accessibility_label(label)
                .on_change(cx.listener(move |this, next: &bool, window, cx| {
                    on_change(this, *next, window, cx);
                })),
        )
}

fn pill_toggle(
    id: impl Into<ElementId>,
    checked: bool,
    palette: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w(px(44.))
        .h(px(26.))
        .rounded_full()
        .px(px(3.))
        .flex()
        .items_center()
        .when(checked, |el| el.justify_end())
        .when(!checked, |el| el.justify_start())
        .bg(if checked {
            palette.accent
        } else {
            palette.track
        })
        .border_1()
        .border_color(if checked {
            palette.accent
        } else {
            palette.border
        })
        .cursor_pointer()
        .hover(|style| style.opacity(0.92))
        .child(
            div()
                .w(px(20.))
                .h(px(20.))
                .rounded_full()
                .bg(rgb(0xFFFFFF))
                .border_1()
                .border_color(palette.segment_border),
        )
        .on_click(on_click)
}

fn segmented_track(palette: Palette) -> gpui_kit::Div {
    div()
        .flex()
        .items_center()
        .h(px(36.))
        .p(px(3.))
        .rounded_full()
        .bg(palette.track)
        .border_1()
        .border_color(palette.border)
        .flex_shrink_0()
}

fn segment_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    palette: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(28.))
        .px_3()
        .rounded_full()
        .flex()
        .items_center()
        .cursor_pointer()
        .whitespace_nowrap()
        .bg(if selected {
            palette.segment
        } else {
            rgba(0x00000000)
        })
        .border_1()
        .border_color(if selected {
            palette.segment_border
        } else {
            rgba(0x00000000)
        })
        .text_color(if selected {
            palette.text
        } else {
            palette.muted
        })
        .text_xs()
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .hover(|style| {
            if selected {
                style.bg(palette.segment)
            } else {
                style.bg(palette.hover).text_color(palette.text)
            }
        })
        .child(label.into())
        .on_click(on_click)
}

fn keycap(label: String, palette: Palette) -> gpui_kit::AnyElement {
    div()
        .h(px(24.))
        .px_2()
        .rounded_md()
        .flex()
        .items_center()
        .bg(palette.segment)
        .border_1()
        .border_color(palette.segment_border)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .font_features(tabular_nums())
        .text_color(palette.text)
        .child(label)
        .into_any_element()
}

fn page_header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    palette: Palette,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .min_w_0()
        .child(
            div()
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text)
                .child(title.into()),
        )
        .child(
            div()
                .max_w(px(580.))
                .text_sm()
                .text_color(palette.muted)
                .whitespace_normal()
                .child(subtitle.into()),
        )
}

fn field_label(label: impl Into<SharedString>, palette: Palette) -> impl IntoElement {
    div()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.muted)
        .whitespace_nowrap()
        .child(label.into())
}

fn chip_button_press(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    palette: Palette,
    on_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(26.))
        .px_2p5()
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .bg(palette.card_alt)
        .border_1()
        .border_color(palette.border)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.text)
        .whitespace_nowrap()
        .hover(|style| {
            style
                .bg(palette.segment)
                .border_color(palette.segment_border)
        })
        .child(label.into())
        .on_mouse_down(MouseButton::Left, on_press)
        .on_click(on_click)
}

fn chip_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    palette: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(26.))
        .px_2p5()
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .bg(palette.card_alt)
        .border_1()
        .border_color(palette.border)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.text)
        .whitespace_nowrap()
        .hover(|style| {
            style
                .bg(palette.segment)
                .border_color(palette.segment_border)
        })
        .child(label.into())
        .on_click(on_click)
}

#[derive(IntoElement)]
struct HotkeySelectTrigger {
    id: SharedString,
    label: String,
    palette: Palette,
    is_open: bool,
}

impl Selectable for HotkeySelectTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.is_open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_open
    }
}

impl RenderOnce for HotkeySelectTrigger {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let palette = self.palette;
        div()
            .id(self.id)
            .w_full()
            .h(px(38.))
            .px_3()
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .bg(if self.is_open {
                palette.segment
            } else {
                palette.canvas
            })
            .border_1()
            .border_color(if self.is_open {
                palette.accent
            } else {
                palette.border
            })
            .cursor_pointer()
            .text_sm()
            .text_color(palette.text)
            .hover(|style| {
                style
                    .bg(palette.segment)
                    .border_color(palette.segment_border)
            })
            .child(
                div()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(self.label),
            )
            .child(
                Icon::new(IconName::ChevronDown)
                    .with_size(px(14.))
                    .text_color(palette.muted),
            )
    }
}

fn hotkey_action_choices(
    lang: AppLanguage,
    profiles: &[chromashift::models::ColorProfile],
) -> Vec<(HotkeyAction, String, String)> {
    let mut choices = vec![
        (
            HotkeyAction::ResetDefault,
            t(lang, "hotkeys.reset"),
            t(lang, "hotkeys.hint.reset"),
        ),
        (
            HotkeyAction::ToggleBypass,
            t(lang, "hotkeys.bypass"),
            t(lang, "hotkeys.hint.bypass"),
        ),
    ];
    for profile in profiles {
        let name = localized_profile_name(&profile.id, &profile.name, lang);
        choices.push((
            HotkeyAction::ActivateProfile {
                profile_id: profile.id.clone(),
            },
            tf(lang, "hotkeys.activate", &[("name", name.clone())]),
            tf(lang, "hotkeys.hint.profile", &[("name", name)]),
        ));
    }
    choices
}

fn hotkey_action_key(action: &HotkeyAction) -> String {
    match action {
        HotkeyAction::ResetDefault => "reset".into(),
        HotkeyAction::ToggleAutoSwitch => "auto".into(),
        HotkeyAction::ToggleBypass => "bypass".into(),
        HotkeyAction::ActivateProfile { profile_id } => format!("profile-{profile_id}"),
    }
}

fn active_label(state: &RuntimeState, lang: AppLanguage) -> String {
    if state.bypass {
        return t(lang, "tray.bypassOn");
    }
    if state.active_source == chromashift::models::ActiveColorSource::Custom {
        return t(lang, "app.custom");
    }
    state
        .config
        .profile_by_id(&state.active_profile_id)
        .map(|profile| localized_profile_name(&profile.id, &profile.name, lang))
        .unwrap_or_else(|| t(lang, "app.desktopColor"))
}

fn error_toast(lang: AppLanguage, err: &str) -> String {
    if err.trim().is_empty() {
        t(lang, "toast.error")
    } else {
        tf(lang, "toast.errorDetail", &[("error", err.to_string())])
    }
}

fn profile_accent(hex: &str, fallback: Rgba) -> Rgba {
    let raw = hex.trim().trim_start_matches('#');
    if raw.len() == 6 {
        if let Ok(value) = u32::from_str_radix(raw, 16) {
            return rgb(value);
        }
    }
    fallback
}

fn profile_label(state: &RuntimeState, profile_id: &str, lang: AppLanguage) -> String {
    state
        .config
        .profile_by_id(profile_id)
        .map(|profile| localized_profile_name(&profile.id, &profile.name, lang))
        .unwrap_or_else(|| profile_id.to_string())
}

fn hotkey_action_label(action: &HotkeyAction, lang: AppLanguage, state: &RuntimeState) -> String {
    match action {
        HotkeyAction::ResetDefault => t(lang, "hotkeys.reset"),
        HotkeyAction::ToggleAutoSwitch => t(lang, "hotkeys.toggle"),
        HotkeyAction::ToggleBypass => t(lang, "hotkeys.bypass"),
        HotkeyAction::ActivateProfile { profile_id } => {
            let name = profile_label(state, profile_id, lang);
            tf(lang, "hotkeys.activate", &[("name", name)])
        }
    }
}

fn hotkey_action_hint(action: &HotkeyAction, lang: AppLanguage, state: &RuntimeState) -> String {
    match action {
        HotkeyAction::ResetDefault => t(lang, "hotkeys.hint.reset"),
        HotkeyAction::ToggleAutoSwitch => t(lang, "hotkeys.hint.auto"),
        HotkeyAction::ToggleBypass => t(lang, "hotkeys.hint.bypass"),
        HotkeyAction::ActivateProfile { profile_id } => {
            let name = profile_label(state, profile_id, lang);
            tf(lang, "hotkeys.hint.profile", &[("name", name)])
        }
    }
}
