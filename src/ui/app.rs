use crate::ui::curve::paint_lut_curve;
use crate::ui::theme::{apply_theme, minimum_window_size, window_size_for_display, Palette};
use chromashift::autostart::apply_autostart;
use chromashift::backup::{export_backup, parse_backup};
use chromashift::engine::Engine;
use chromashift::hotkeys::{format_accelerator, keycap_labels, HotkeyService};
use chromashift::i18n::{localized_profile_name, t, tf};
use chromashift::matching::{executable_name, open_apps_for_picker};
use chromashift::models::{
    AppColorMode, AppConfig, AppLanguage, AppRule, AppTheme, ColorAdjustments, HotkeyAction,
    HotkeyBinding, ProcessInfo, RuntimeState,
};
use chromashift::paths::APP_VERSION;
use chromashift::profiles::{
    create_custom_profile, delete_custom_profile, duplicate_profile, is_builtin_profile,
};
use chromashift::session::{display_title, Session, View};
use chromashift::tray::{TrayCommand, TrayService};
use chromashift::updater::{fetch_latest_release, open_external_url, GithubUpdateCheck};
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    input::{Input, InputState},
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
    Disableable, Sizable, WindowExt,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

pub fn run() {
    if !chromashift::instance::claim_single_instance() {
        chromashift::crashlog::log_fatal(
            "another ChromaShift instance is already running; exiting",
        );
        return;
    }
    chromashift::crashlog::log_startup("single-instance lock acquired");
    application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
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
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| ChromaApp::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}

fn env_pixels(name: &str) -> Option<Pixels> {
    std::env::var(name)
        .ok()
        .and_then(|raw| raw.parse::<f32>().ok())
        .filter(|value| *value >= 320.0)
        .map(px)
}

struct SliderBank {
    brightness: Entity<SliderState>,
    contrast: Entity<SliderState>,
    gamma: Entity<SliderState>,
    temperature: Entity<SliderState>,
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
    app_exe: Entity<InputState>,
    hotkeys: HotkeyService,
    open_apps: Vec<ProcessInfo>,
    recording_hotkey: Option<String>,
    focus_handle: FocusHandle,
    tray: TrayService,
    foreground_rx: Receiver<chromashift::models::ForegroundApp>,
    update: Option<GithubUpdateCheck>,
    checking_update: bool,
    last_applied: Option<(ColorAdjustments, String)>,
    hidden_to_tray: bool,
    applied_theme: AppTheme,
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
        let app_exe = cx.new(|cx| InputState::new(window, cx).placeholder("app.exe"));
        let mut hotkeys = HotkeyService::new();
        let _ = hotkeys.sync(&state.config.hotkeys);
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
            app_exe,
            hotkeys,
            open_apps: Vec::new(),
            recording_hotkey: None,
            focus_handle: cx.focus_handle(),
            tray,
            foreground_rx,
            update: None,
            checking_update: false,
            last_applied,
            hidden_to_tray: false,
            applied_theme,
            last_preview_at: None,
            preview_dirty: false,
            last_shown_error,
            _subscriptions: Vec::new(),
        };
        app.bind_sliders(window, cx);
        app.start_background(cx);
        app.refresh_open_apps();
        window.focus(&app.focus_handle, cx);
        app
    }

    fn bind_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pairs: [(Entity<SliderState>, SliderField); 11] = [
            (self.sliders.brightness.clone(), SliderField::Brightness),
            (self.sliders.contrast.clone(), SliderField::Contrast),
            (self.sliders.gamma.clone(), SliderField::Gamma),
            (self.sliders.temperature.clone(), SliderField::Temperature),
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
                app.check_updates(cx);
            });
        })
        .detach();
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        while let Ok(foreground) = self.foreground_rx.try_recv() {
            let _ = self.engine.handle_foreground(foreground);
        }
        let _ = self.engine.tick_schedule();
        if self.hotkeys.poll(&self.engine) {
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
            TrayCommand::ToggleAuto => {
                let _ = self.engine.toggle_auto_switch();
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
        match self.engine.preview_adjustments(
            self.session.draft.clone(),
            self.session.draft_display_id.clone(),
        ) {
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
        set_slider(&self.sliders.vibrance, draft.vibrance, window, cx);
        set_slider(&self.sliders.gain_r, draft.gain_r * 100.0, window, cx);
        set_slider(&self.sliders.gain_g, draft.gain_g * 100.0, window, cx);
        set_slider(&self.sliders.gain_b, draft.gain_b * 100.0, window, cx);
        set_slider(&self.sliders.gamma_r, draft.gamma_r * 100.0, window, cx);
        set_slider(&self.sliders.gamma_g, draft.gamma_g * 100.0, window, cx);
        set_slider(&self.sliders.gamma_b, draft.gamma_b * 100.0, window, cx);
    }

    fn persist(&mut self, config: AppConfig) {
        let start = config.settings.start_with_windows;
        if let Ok(state) = self.engine.save_config(config) {
            let _ = apply_autostart(start);
            let _ = self.hotkeys.sync(&state.config.hotkeys);
            self.state = state;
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
        self.checking_update = true;
        cx.notify();
        let result = fetch_latest_release(APP_VERSION);
        self.update = Some(result);
        self.checking_update = false;
        cx.notify();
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
}

impl SliderBank {
    fn from_adjustments(adjustments: &ColorAdjustments, cx: &mut Context<ChromaApp>) -> Self {
        Self {
            brightness: slider(cx, 40.0, 160.0, adjustments.brightness * 100.0, 1.0),
            contrast: slider(cx, 40.0, 180.0, adjustments.contrast * 100.0, 1.0),
            gamma: slider(cx, 40.0, 280.0, adjustments.gamma * 100.0, 1.0),
            temperature: slider(cx, 1000.0, 10000.0, adjustments.temperature as f32, 50.0),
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
        "per-app" | "perapp" => Some(View::PerApp),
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
                                View::PerApp => {
                                    self.render_per_app(lang, palette, cx).into_any_element()
                                }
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
    }
}

impl ChromaApp {
    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.safety.is_some() {
            return;
        }
        if self.recording_hotkey.is_some() {
            self.capture_hotkey(event, cx);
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
            (View::Color, "nav.color"),
            (View::Profiles, "nav.profiles"),
            (View::PerApp, "nav.perApp"),
            (View::Keys, "nav.hotkeys"),
            (View::Settings, "nav.settings"),
        ];
        let dark = self.dark();
        let nav_pad = if compact { px(8.) } else { px(12.) };
        div()
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .h(px(54.))
            .px_4()
            .bg(palette.sidebar)
            .border_b_1()
            .border_color(palette.border)
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(brand_mark(palette))
                    .when(show_wordmark, |el| {
                        el.child(
                            div()
                                .text_sm()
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
                    .h(px(34.))
                    .p(px(3.))
                    .rounded_full()
                    .bg(palette.track)
                    .border_1()
                    .border_color(palette.border)
                    .flex_shrink_0()
                    .children(nav.into_iter().map(|(view, key)| {
                        let active = self.session.view == view;
                        div()
                            .id(SharedString::from(format!("nav-{key}")))
                            .h(px(28.))
                            .px(nav_pad)
                            .rounded_full()
                            .flex()
                            .items_center()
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
                            .child(t(lang, key).to_string())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.session.view = view;
                                if view == View::PerApp {
                                    this.refresh_open_apps();
                                }
                                if view != View::Keys {
                                    this.recording_hotkey = None;
                                }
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
                            .h(px(34.))
                            .px_3()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .bg(palette.track)
                            .border_1()
                            .border_color(palette.border)
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette.text)
                            .whitespace_nowrap()
                            .hover(|style| style.bg(palette.hover))
                            .child(if dark {
                                t(lang, "settings.light")
                            } else {
                                t(lang, "settings.dark")
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                let mut config = this.state.config.clone();
                                config.settings.theme = if this.dark() {
                                    AppTheme::Light
                                } else {
                                    AppTheme::Dark
                                };
                                this.persist(config);
                                cx.notify();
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
                cx.listener(|this: &mut ChromaApp, _, _, cx| {
                    let mut config = this.state.config.clone();
                    config.settings.language = AppLanguage::Es;
                    this.persist(config);
                    cx.notify();
                }),
            ))
            .child(segment_button(
                "lang-en",
                "EN",
                lang == AppLanguage::En,
                palette,
                cx.listener(|this: &mut ChromaApp, _, _, cx| {
                    let mut config = this.state.config.clone();
                    config.settings.language = AppLanguage::En;
                    this.persist(config);
                    cx.notify();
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
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .min_w_0()
            .child(div().text_xs().text_color(palette.muted).child(format!(
                "{} · {}",
                t(lang, "app.active"),
                active_label(&self.state, lang)
            )))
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
                    .gap_4()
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
                    .gap_4()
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
                            .px_3()
                            .py_1()
                            .rounded_full()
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
                            .text_sm()
                            .text_color(if selected {
                                palette.accent
                            } else {
                                palette.text
                            })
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
        let presets = [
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
        ];
        div()
            .flex()
            .flex_wrap()
            .gap_3()
            .w_full()
            .min_w_0()
            .children(presets.into_iter().map(|(key, adjustments, color)| {
                div()
                    .id(SharedString::from(format!("preset-{key}")))
                    .flex_1()
                    .min_w(px(140.))
                    .p_3()
                    .rounded(px(16.))
                    .bg(palette.card)
                    .border_1()
                    .border_color(palette.border)
                    .cursor_pointer()
                    .hover(|style| style.bg(palette.accent_soft))
                    .whitespace_nowrap()
                    .child(div().h(px(8.)).w_full().rounded_full().bg(color).mb_3())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(color))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(palette.text)
                                    .child(t(lang, key).to_string()),
                            ),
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
                    t(lang, "color.temperature"),
                    format!("{} K", draft.temperature),
                    &self.sliders.temperature,
                    palette,
                    temperature_fill(draft.temperature),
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
                    rgb(0xFF453A),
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
                    rgb(0x0A84FF),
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
                        .child(
                            Switch::new("per-channel")
                                .checked(draft.per_channel_gamma)
                                .on_change(cx.listener(|this, checked, window, cx| {
                                    let mut next = this.session.draft.clone();
                                    next.per_channel_gamma = *checked;
                                    this.session.set_draft(next);
                                    this.preview_now(window, cx);
                                    cx.notify();
                                })),
                        ),
                )
                .when(draft.per_channel_gamma, |el| {
                    el.child(hairline(palette))
                        .child(slider_row(
                            t(lang, "color.red"),
                            format!("{:.2}", draft.gamma_r),
                            &self.sliders.gamma_r,
                            palette,
                            rgb(0xFF453A),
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
                            rgb(0x0A84FF),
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
                    .max_w(px(520.))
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
                            .child(t(lang, "pending.title")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .flex_shrink_0()
                            .child(
                                Button::new("discard")
                                    .label(t(lang, "pending.discard"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.discard_draft(window, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("confirm")
                                    .primary()
                                    .label(t(lang, "pending.confirm"))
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
                    .child(div().mt_3().text_sm().child(tf(
                        lang,
                        "safety.countdown",
                        &[("seconds", seconds.to_string())],
                    )))
                    .child(
                        div()
                            .mt_4()
                            .flex()
                            .flex_wrap()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("revert")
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

    fn render_profiles(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(Input::new(&self.profile_name).w(px(240.)).max_w_full())
                    .child(
                        Button::new("save-profile")
                            .primary()
                            .label(t(lang, "profiles.saveCurrent"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let name = this.profile_name.read(cx).value().to_string();
                                let mut config = this.state.config.clone();
                                config
                                    .profiles
                                    .push(create_custom_profile(&name, this.session.draft.clone()));
                                this.persist(config);
                                window.push_notification(
                                    t(this.lang(), "toast.profileSaved").to_string(),
                                    cx,
                                );
                                cx.notify();
                            })),
                    ),
            )
            .children(self.state.config.profiles.iter().map(|profile| {
                let id = profile.id.clone();
                let builtin = is_builtin_profile(profile);
                let name = localized_profile_name(&profile.id, &profile.name, lang);
                grouped_card(
                    palette,
                    div()
                        .px_4()
                        .py_3()
                        .flex()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(palette.text)
                                        .child(name),
                                )
                                .child(div().text_xs().text_color(palette.muted).child(
                                    if builtin {
                                        t(lang, "profiles.builtin")
                                    } else {
                                        t(lang, "profiles.custom")
                                    },
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    Button::new(SharedString::from(format!("apply-{id}")))
                                        .small()
                                        .label(t(lang, "profiles.activate"))
                                        .on_click(cx.listener({
                                            let id = id.clone();
                                            move |this, _, window, cx| {
                                                match this.engine.apply_profile(&id) {
                                                    Ok(_) => {
                                                        this.refresh_from_engine();
                                                        if let Some(profile) =
                                                            this.state.config.profile_by_id(&id)
                                                        {
                                                            this.session.set_draft(
                                                                profile.adjustments.clone(),
                                                            );
                                                        }
                                                        this.session.view = View::Color;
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
                                .child(
                                    Button::new(SharedString::from(format!("dup-{id}")))
                                        .small()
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
                                        .label(t(lang, "profiles.delete"))
                                        .disabled(builtin)
                                        .on_click(cx.listener({
                                            let id = id.clone();
                                            move |this, _, window, cx| {
                                                let mut config = this.state.config.clone();
                                                if delete_custom_profile(&mut config.profiles, &id)
                                                {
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
                        ),
                )
            }))
    }

    fn refresh_open_apps(&mut self) {
        self.open_apps = open_apps_for_picker(self.engine.list_processes());
    }

    fn add_app_rule(&mut self, executable: String, label: String, cx: &mut Context<Self>) {
        let executable = executable.trim().to_string();
        if executable.is_empty() {
            return;
        }
        let already = self
            .state
            .config
            .app_rules
            .iter()
            .any(|rule| executable_name(&rule.executable) == executable_name(&executable));
        if already {
            return;
        }
        let mut config = self.state.config.clone();
        config.app_rules.push(AppRule {
            id: format!("rule-{}", uuid::Uuid::new_v4()),
            executable,
            label,
            enabled: true,
            color_mode: AppColorMode::Custom,
            profile_id: String::new(),
            adjustments: self.session.draft.clone(),
        });
        self.persist(config);
        cx.notify();
    }

    fn render_per_app(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let added: Vec<String> = self
            .state
            .config
            .app_rules
            .iter()
            .map(|rule| executable_name(&rule.executable))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(section_title(t(lang, "perApp.openTitle"), palette.text))
                    .child(
                        Button::new("refresh-apps")
                            .h(px(34.))
                            .label(t(lang, "perApp.refresh"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_open_apps();
                                cx.notify();
                            })),
                    ),
            )
            .child(if self.open_apps.is_empty() {
                grouped_card(
                    palette,
                    div()
                        .p_4()
                        .text_sm()
                        .text_color(palette.muted)
                        .child(t(lang, "perApp.openEmpty")),
                )
                .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(self.open_apps.iter().map(|app| {
                        let exe = if app.name.trim().is_empty() {
                            executable_name(&app.path)
                        } else {
                            app.name.clone()
                        };
                        let added_already = added.iter().any(|name| name == &executable_name(&exe));
                        let title = if app.title.trim().is_empty() {
                            exe.clone()
                        } else {
                            app.title.clone()
                        };
                        grouped_card(
                            palette,
                            div()
                                .px_4()
                                .py_3()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(palette.muted)
                                                .child(exe.clone()),
                                        ),
                                )
                                .child(if added_already {
                                    div()
                                        .h(px(28.))
                                        .px_3()
                                        .rounded_full()
                                        .flex()
                                        .items_center()
                                        .bg(palette.accent)
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .child(t(lang, "perApp.added"))
                                        .into_any_element()
                                } else {
                                    Button::new(SharedString::from(format!("add-open-{exe}")))
                                        .primary()
                                        .h(px(34.))
                                        .label(t(lang, "perApp.addShort"))
                                        .on_click(cx.listener({
                                            let exe = exe.clone();
                                            let title = app.title.clone();
                                            move |this, _, _, cx| {
                                                this.add_app_rule(exe.clone(), title.clone(), cx);
                                            }
                                        }))
                                        .into_any_element()
                                }),
                        )
                    }))
                    .into_any_element()
            })
            .child(section_title(t(lang, "perApp.manualTitle"), palette.text))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(Input::new(&self.app_exe).w(px(280.)).max_w_full())
                    .child(
                        Button::new("add-app")
                            .primary()
                            .label(t(lang, "perApp.add"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let exe = this.app_exe.read(cx).value().to_string();
                                this.add_app_rule(exe, String::new(), cx);
                            })),
                    ),
            )
            .when(self.state.config.app_rules.is_empty(), |el| {
                el.child(grouped_card(
                    palette,
                    div()
                        .p_4()
                        .child(section_title(t(lang, "perApp.emptyTitle"), palette.text))
                        .child(
                            div()
                                .text_sm()
                                .text_color(palette.muted)
                                .whitespace_normal()
                                .child(t(lang, "perApp.emptyBody")),
                        ),
                ))
            })
            .children(self.state.config.app_rules.iter().map(|rule| {
                let id = rule.id.clone();
                grouped_card(
                    palette,
                    div()
                        .px_4()
                        .py_3()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div().min_w_0().child(rule.executable.clone()).child(
                                div()
                                    .text_xs()
                                    .text_color(palette.muted)
                                    .child(if rule.enabled {
                                        t(lang, "perApp.enabled")
                                    } else {
                                        t(lang, "perApp.disabled")
                                    }),
                            ),
                        )
                        .child(
                            Button::new(SharedString::from(format!("del-rule-{id}")))
                                .small()
                                .label(t(lang, "perApp.delete"))
                                .on_click(cx.listener({
                                    let id = id.clone();
                                    move |this, _, _, cx| {
                                        let mut config = this.state.config.clone();
                                        config.app_rules.retain(|rule| rule.id != id);
                                        this.persist(config);
                                        cx.notify();
                                    }
                                })),
                        ),
                )
            }))
    }

    fn capture_hotkey(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(binding_id) = self.recording_hotkey.clone() else {
            return;
        };
        let key = event.keystroke.key.as_str();
        if key.eq_ignore_ascii_case("escape") {
            self.recording_hotkey = None;
            cx.notify();
            return;
        }
        let mods = event.keystroke.modifiers;
        let Some(accelerator) =
            format_accelerator(mods.control, mods.alt, mods.shift, mods.platform, key)
        else {
            return;
        };
        let duplicate = self.state.config.hotkeys.iter().any(|binding| {
            binding.id != binding_id && binding.accelerator.eq_ignore_ascii_case(&accelerator)
        });
        if duplicate {
            return;
        }
        let mut config = self.state.config.clone();
        if let Some(binding) = config
            .hotkeys
            .iter_mut()
            .find(|binding| binding.id == binding_id)
        {
            binding.accelerator = accelerator;
        }
        self.persist(config);
        self.recording_hotkey = None;
        cx.notify();
    }

    fn render_keys(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .child(section_title(t(lang, "hotkeys.title"), palette.text))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(palette.muted)
                                    .whitespace_normal()
                                    .child(t(lang, "hotkeys.subtitle")),
                            ),
                    )
                    .child(
                        Button::new("add-hotkey")
                            .primary()
                            .h(px(34.))
                            .label(t(lang, "hotkeys.add"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let id = format!("hk-{}", uuid::Uuid::new_v4());
                                let mut config = this.state.config.clone();
                                config.hotkeys.push(HotkeyBinding {
                                    id: id.clone(),
                                    accelerator: String::new(),
                                    action: HotkeyAction::ResetDefault,
                                });
                                this.persist(config);
                                this.recording_hotkey = Some(id);
                                window.focus(&this.focus_handle, cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(grouped_card(
                palette,
                div()
                    .p_4()
                    .child(section_title(t(lang, "shortcuts.title"), palette.text))
                    .child(
                        div()
                            .text_sm()
                            .text_color(palette.muted)
                            .whitespace_normal()
                            .child(t(lang, "shortcuts.hint")),
                    )
                    .child(
                        div()
                            .mt_2()
                            .text_sm()
                            .child(format!("Ctrl+Z  ·  {}", t(lang, "shortcuts.undo"))),
                    )
                    .child(
                        div()
                            .text_sm()
                            .child(format!("Ctrl+Y  ·  {}", t(lang, "shortcuts.redo"))),
                    )
                    .child(
                        div()
                            .text_sm()
                            .child(format!("Enter  ·  {}", t(lang, "shortcuts.confirm"))),
                    )
                    .child(
                        div()
                            .text_sm()
                            .child(format!("Esc  ·  {}", t(lang, "shortcuts.discard"))),
                    ),
            ))
            .children(self.state.config.hotkeys.iter().map(|binding| {
                let id = binding.id.clone();
                let recording = self.recording_hotkey.as_deref() == Some(id.as_str());
                grouped_card(
                    palette,
                    div()
                        .px_4()
                        .py_3()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("hk-action-{id}")))
                                        .h(px(34.))
                                        .px_3()
                                        .rounded_full()
                                        .flex()
                                        .items_center()
                                        .bg(palette.track)
                                        .border_1()
                                        .border_color(palette.border)
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .hover(|style| style.bg(palette.hover))
                                        .child(hotkey_label(binding, lang, &self.state))
                                        .on_click(cx.listener({
                                            let id = id.clone();
                                            move |this, _, _, cx| {
                                                let mut config = this.state.config.clone();
                                                if let Some(binding) = config
                                                    .hotkeys
                                                    .iter_mut()
                                                    .find(|item| item.id == id)
                                                {
                                                    binding.action = next_hotkey_action(
                                                        &binding.action,
                                                        &config.profiles,
                                                    );
                                                }
                                                this.persist(config);
                                                cx.notify();
                                            }
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("hk-del-{id}")))
                                        .small()
                                        .label(t(lang, "hotkeys.delete"))
                                        .on_click(cx.listener({
                                            let id = id.clone();
                                            move |this, _, _, cx| {
                                                let mut config = this.state.config.clone();
                                                config.hotkeys.retain(|item| item.id != id);
                                                if this.recording_hotkey.as_deref()
                                                    == Some(id.as_str())
                                                {
                                                    this.recording_hotkey = None;
                                                }
                                                this.persist(config);
                                                cx.notify();
                                            }
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("hk-record-{id}")))
                                        .min_h(px(34.))
                                        .px_3()
                                        .py_1()
                                        .rounded_lg()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .flex_1()
                                        .min_w(px(180.))
                                        .cursor_pointer()
                                        .bg(palette.canvas)
                                        .border_1()
                                        .border_color(if recording {
                                            palette.danger
                                        } else {
                                            palette.border
                                        })
                                        .when(recording, |el| {
                                            el.child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(palette.danger)
                                                    .child(t(lang, "hotkeys.recording")),
                                            )
                                        })
                                        .when(!recording, |el| {
                                            if binding.accelerator.trim().is_empty() {
                                                el.child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(palette.muted)
                                                        .child(t(lang, "hotkeys.none")),
                                                )
                                            } else {
                                                el.children(
                                                    keycap_labels(&binding.accelerator)
                                                        .into_iter()
                                                        .enumerate()
                                                        .flat_map(|(index, label)| {
                                                            let mut parts = Vec::new();
                                                            if index > 0 {
                                                                parts.push(
                                                                    div()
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
                                            }
                                        })
                                        .on_click(cx.listener({
                                            let id = id.clone();
                                            move |this, _, window, cx| {
                                                this.recording_hotkey = Some(id.clone());
                                                window.focus(&this.focus_handle, cx);
                                                cx.notify();
                                            }
                                        })),
                                )
                                .child(if recording {
                                    Button::new(SharedString::from(format!("hk-stop-{id}")))
                                        .h(px(34.))
                                        .label(t(lang, "hotkeys.stop"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.recording_hotkey = None;
                                            cx.notify();
                                        }))
                                        .into_any_element()
                                } else {
                                    Button::new(SharedString::from(format!("hk-start-{id}")))
                                        .h(px(34.))
                                        .label(t(lang, "hotkeys.record"))
                                        .on_click(cx.listener({
                                            let id = id.clone();
                                            move |this, _, window, cx| {
                                                this.recording_hotkey = Some(id.clone());
                                                window.focus(&this.focus_handle, cx);
                                                cx.notify();
                                            }
                                        }))
                                        .into_any_element()
                                }),
                        ),
                )
            }))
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
            .gap_4()
            .w_full()
            .min_w_0()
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
                                            cx.listener(|this: &mut ChromaApp, _, _, cx| {
                                                let mut config = this.state.config.clone();
                                                config.settings.theme = AppTheme::Dark;
                                                this.persist(config);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(segment_button(
                                            "theme-light",
                                            t(lang, "settings.light"),
                                            settings.theme == AppTheme::Light,
                                            palette,
                                            cx.listener(|this: &mut ChromaApp, _, _, cx| {
                                                let mut config = this.state.config.clone();
                                                config.settings.theme = AppTheme::Light;
                                                this.persist(config);
                                                cx.notify();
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
                            |this, checked| {
                                let mut config = this.state.config.clone();
                                config.settings.start_with_windows = checked;
                                this.persist(config);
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
                            |this, checked| {
                                let mut config = this.state.config.clone();
                                config.settings.minimize_to_tray = checked;
                                this.persist(config);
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
                            |this, checked| {
                                let mut config = this.state.config.clone();
                                config.settings.restore_on_exit = checked;
                                this.persist(config);
                            },
                        ))
                        .child(hairline(palette))
                        .child(toggle_row(
                            t(lang, "settings.autoTitle"),
                            t(lang, "settings.autoBody"),
                            "auto",
                            settings.auto_switch,
                            palette,
                            cx,
                            |this, checked| {
                                let _ = this.engine.set_auto_switch(checked);
                                this.refresh_from_engine();
                            },
                        )),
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
                                        .label(t(lang, "backup.import"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            if let Some(path) = rfd::FileDialog::new().pick_file() {
                                                match std::fs::read_to_string(path)
                                                    .ok()
                                                    .and_then(|raw| parse_backup(&raw).ok())
                                                {
                                                    Some(config) => {
                                                        this.persist(config);
                                                        this.refresh_from_engine();
                                                        window.push_notification(
                                                            t(this.lang(), "backup.imported")
                                                                .to_string(),
                                                            cx,
                                                        );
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
                                .label(if self.checking_update {
                                    t(lang, "updates.checking")
                                } else {
                                    t(lang, "updates.check")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.check_updates(cx);
                                })),
                        )
                        .when_some(status, |el, check| {
                            if check.status == "available" {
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
                                .child(
                                    Button::new("download-update")
                                        .primary()
                                        .label(t(lang, "updates.download"))
                                        .on_click({
                                            let url = check
                                                .download_url
                                                .clone()
                                                .or(check.release_url.clone());
                                            move |_, _, _| {
                                                if let Some(url) = url.as_deref() {
                                                    let _ = open_external_url(url);
                                                }
                                            }
                                        }),
                                )
                            } else if check.status == "current" {
                                el.child(tf(
                                    lang,
                                    "updates.upToDate",
                                    &[("version", APP_VERSION.into())],
                                ))
                            } else {
                                el.child(t(lang, "updates.unavailable"))
                            }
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
                        .child(div().text_sm().child(format!(
                            "{}: {}",
                            t(lang, "backend.platform"),
                            self.state.backend.platform
                        )))
                        .child(div().text_sm().child(format!(
                            "{}: {}",
                            t(lang, "backend.gamma"),
                            if self.state.backend.gamma_available {
                                t(lang, "backend.ready")
                            } else {
                                t(lang, "backend.unavailable")
                            }
                        )))
                        .child(div().text_sm().whitespace_normal().child(format!(
                            "{}: {}",
                            t(lang, "backend.color"),
                            self.state.backend.gamma_detail
                        )))
                        .when_some(self.state.last_error.clone(), |el, err| {
                            el.child(
                                div()
                                    .mt_2()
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

fn section_title(label: impl Into<SharedString>, text: Rgba) -> impl IntoElement {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(text)
        .child(label.into())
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
                        .text_color(palette.muted)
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
    on_change: impl Fn(&mut ChromaApp, bool) + 'static,
) -> impl IntoElement {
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
                .child(div().text_sm().child(title.into()))
                .child(
                    div()
                        .text_xs()
                        .text_color(palette.muted)
                        .whitespace_normal()
                        .child(body.into()),
                ),
        )
        .child(Switch::new(id).checked(checked).on_change(cx.listener(
            move |this, value, _, cx| {
                on_change(this, *value);
                cx.notify();
            },
        )))
}

fn brand_mark(palette: Palette) -> impl IntoElement {
    div()
        .w(px(22.))
        .h(px(22.))
        .rounded(px(6.))
        .bg(palette.track)
        .border_1()
        .border_color(palette.border)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(2.))
        .child(div().w(px(3.)).h(px(12.)).rounded_full().bg(rgb(0xFF6B8A)))
        .child(div().w(px(3.)).h(px(12.)).rounded_full().bg(rgb(0x3DDC97)))
        .child(div().w(px(3.)).h(px(12.)).rounded_full().bg(rgb(0x8B7CFF)))
}

fn segmented_track(palette: Palette) -> gpui_kit::Div {
    div()
        .flex()
        .items_center()
        .h(px(34.))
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
        .text_color(palette.text)
        .child(label)
        .into_any_element()
}

fn next_hotkey_action(
    current: &HotkeyAction,
    profiles: &[chromashift::models::ColorProfile],
) -> HotkeyAction {
    let mut actions = vec![
        HotkeyAction::ResetDefault,
        HotkeyAction::ToggleAutoSwitch,
        HotkeyAction::ToggleBypass,
    ];
    actions.extend(
        profiles
            .iter()
            .map(|profile| HotkeyAction::ActivateProfile {
                profile_id: profile.id.clone(),
            }),
    );
    let index = actions
        .iter()
        .position(|action| action == current)
        .unwrap_or(0);
    actions[(index + 1) % actions.len()].clone()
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

fn hotkey_label(
    binding: &chromashift::models::HotkeyBinding,
    lang: AppLanguage,
    state: &RuntimeState,
) -> String {
    match &binding.action {
        chromashift::models::HotkeyAction::ResetDefault => t(lang, "hotkeys.reset"),
        chromashift::models::HotkeyAction::ToggleAutoSwitch => t(lang, "hotkeys.toggle"),
        chromashift::models::HotkeyAction::ToggleBypass => t(lang, "hotkeys.bypass"),
        chromashift::models::HotkeyAction::ActivateProfile { profile_id } => {
            let name = state
                .config
                .profile_by_id(profile_id)
                .map(|profile| localized_profile_name(&profile.id, &profile.name, lang))
                .unwrap_or_else(|| profile_id.clone());
            tf(lang, "hotkeys.activate", &[("name", name)])
        }
    }
}
