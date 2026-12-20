use crate::ui::curve::paint_lut_curve;
use chromashift::autostart::apply_autostart;
use chromashift::backup::{export_backup, parse_backup};
use chromashift::engine::Engine;
use chromashift::hotkeys::HotkeyService;
use chromashift::i18n::{localized_profile_name, t, tf};
use chromashift::models::{
    AppColorMode, AppConfig, AppLanguage, AppRule, AppTheme, ColorAdjustments, RuntimeState,
};
use chromashift::paths::APP_VERSION;
use chromashift::profiles::{
    create_custom_profile, delete_custom_profile, duplicate_profile, is_builtin_profile,
};
use chromashift::session::{display_resolution, display_title, Session, View};
use chromashift::tray::{TrayCommand, TrayService};
use chromashift::updater::{fetch_latest_release, open_external_url, GithubUpdateCheck};
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    input::{Input, InputState},
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
    Disableable, Selectable, Sizable, Theme, ThemeMode, WindowExt,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub fn run() {
    if !claim_single_instance() {
        return;
    }
    application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            let bounds = Bounds::centered(None, size(px(1180.), px(780.)), cx);
            open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some(format!("ChromaShift {APP_VERSION}").into()),
                        appears_transparent: false,
                        traffic_light_position: None,
                    }),
                    window_min_size: Some(size(px(960.), px(680.))),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| ChromaApp::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}

fn claim_single_instance() -> bool {
    let dir = chromashift::paths::default_config_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("chromashift.lock");
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(mut file) => {
            use std::io::Write;
            let _ = write!(file, "{}", std::process::id());
            true
        }
        Err(_) => {
            // Stale lock from a previous crash: replace it if the pid is gone.
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(pid) = raw.trim().parse::<u32>() {
                    if pid_alive(pid) {
                        return false;
                    }
                }
            }
            let _ = std::fs::write(&path, std::process::id().to_string());
            true
        }
    }
}

fn pid_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        std::path::Path::new(&format!(r"\\.\pipe\")).exists() && pid > 0
    }
    #[cfg(not(windows))]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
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
    night_start: Entity<InputState>,
    night_end: Entity<InputState>,
    hotkeys: HotkeyService,
    tray: TrayService,
    foreground_rx: Receiver<chromashift::models::ForegroundApp>,
    update: Option<GithubUpdateCheck>,
    checking_update: bool,
    last_applied: Option<(ColorAdjustments, String)>,
    hidden_to_tray: bool,
    _subscriptions: Vec<Subscription>,
}

impl ChromaApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (engine, foreground_rx) = Engine::initialize().expect("engine");
        let state = engine.snapshot();
        apply_theme(state.config.settings.theme, cx);
        let session = Session::from_state(&state);
        let sliders = SliderBank::from_adjustments(&session.draft, cx);
        let profile_name = cx.new(|cx| InputState::new(window, cx).placeholder("Nombre"));
        let app_exe = cx.new(|cx| InputState::new(window, cx).placeholder("app.exe"));
        let night_start = cx.new(|cx| {
            InputState::new(window, cx).default_value(state.config.schedule.night_start.clone())
        });
        let night_end = cx.new(|cx| {
            InputState::new(window, cx).default_value(state.config.schedule.night_end.clone())
        });
        let mut hotkeys = HotkeyService::new();
        let _ = hotkeys.sync(&state.config.hotkeys);
        let tray = TrayService::new(&engine);
        if state.config.settings.start_with_windows {
            let _ = apply_autostart(true);
        }

        let mut app = Self {
            engine,
            session,
            state,
            sliders,
            profile_name,
            app_exe,
            night_start,
            night_end,
            hotkeys,
            tray,
            foreground_rx,
            update: None,
            checking_update: false,
            last_applied: None,
            hidden_to_tray: false,
            _subscriptions: Vec::new(),
        };
        app.bind_sliders(window, cx);
        app.start_background(cx);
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
                move |this, _, event: &SliderEvent, _, cx| {
                    if let SliderEvent::Change(value) = event {
                        this.apply_slider(field, value.start());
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
        self.state = next;
    }

    fn apply_slider(&mut self, field: SliderField, value: f32) {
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
            apply_theme_later(state.config.settings.theme);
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
            Err(_) => {
                window.push_notification(t(self.lang(), "toast.error").to_string(), cx);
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

fn apply_theme(theme: AppTheme, cx: &mut App) {
    Theme::change(
        if theme == AppTheme::Light {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        },
        None,
        cx,
    );
}

fn apply_theme_later(_theme: AppTheme) {}

impl Render for ChromaApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        apply_theme(self.state.config.settings.theme, cx);
        self.sync_sliders(window, cx);
        let lang = self.lang();
        let dark = self.dark();
        let pending = self.session.has_pending(&self.state);
        let bg = if dark { rgb(0x111113) } else { rgb(0xf4f4f5) };
        let sidebar = if dark { rgb(0x17171a) } else { rgb(0xffffff) };
        let card = if dark { rgb(0x1c1c20) } else { rgb(0xffffff) };
        let border = if dark { rgb(0x2a2a2e) } else { rgb(0xe4e4e7) };
        let muted = if dark { rgb(0xa1a1aa) } else { rgb(0x71717a) };
        let text = if dark { rgb(0xf4f4f5) } else { rgb(0x18181b) };
        let accent = rgb(0x3b82f6);

        div()
            .id("chromashift-root")
            .size_full()
            .flex()
            .bg(bg)
            .text_color(text)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_key(event, window, cx);
            }))
            .child(self.render_sidebar(
                lang,
                Palette {
                    sidebar,
                    border,
                    muted,
                    text,
                    accent,
                },
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(self.render_header(lang, muted, text, cx))
                    .child(
                        div()
                            .id("workspace")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px_8()
                            .py_4()
                            .child(match self.session.view {
                                View::Color => self
                                    .render_color(lang, card, border, muted, text, cx)
                                    .into_any_element(),
                                View::PerApp => self
                                    .render_per_app(lang, card, border, muted, text, cx)
                                    .into_any_element(),
                                View::Profiles => self
                                    .render_profiles(lang, card, border, muted, text, cx)
                                    .into_any_element(),
                                View::Schedule => self
                                    .render_schedule(lang, card, border, muted, text, cx)
                                    .into_any_element(),
                                View::Keys => self
                                    .render_keys(lang, card, border, muted, text)
                                    .into_any_element(),
                                View::Settings => self
                                    .render_settings(lang, card, border, muted, text, cx)
                                    .into_any_element(),
                            }),
                    )
                    .when(pending && self.session.safety.is_none(), |el| {
                        el.child(self.render_pending(lang, card, border, cx))
                    })
                    .when(self.session.safety.is_some(), |el| {
                        el.child(self.render_safety(lang, card, border, cx))
                    }),
            )
    }
}

impl ChromaApp {
    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.safety.is_some() {
            return;
        }
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        if (mods.control || mods.platform) && key.eq_ignore_ascii_case("z") && !mods.shift {
            self.session.undo();
            cx.notify();
            return;
        }
        if (mods.control || mods.platform)
            && (key.eq_ignore_ascii_case("y") || (key.eq_ignore_ascii_case("z") && mods.shift))
        {
            self.session.redo();
            cx.notify();
            return;
        }
        if key == "enter" && self.session.has_pending(&self.state) {
            self.confirm_draft(window, cx);
            cx.notify();
        }
        if key == "escape" && self.session.has_pending(&self.state) {
            self.session.discard(&self.state);
            window.push_notification(t(self.lang(), "toast.discarded").to_string(), cx);
            cx.notify();
        }
    }

    fn render_sidebar(
        &self,
        lang: AppLanguage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sidebar = palette.sidebar;
        let border = palette.border;
        let muted = palette.muted;
        let text = palette.text;
        let accent = palette.accent;
        let nav = [
            (View::Color, "nav.color"),
            (View::PerApp, "nav.perApp"),
            (View::Profiles, "nav.profiles"),
            (View::Schedule, "schedule.nav"),
            (View::Keys, "nav.hotkeys"),
            (View::Settings, "nav.settings"),
        ];
        div()
            .w(px(232.))
            .h_full()
            .flex()
            .flex_col()
            .bg(sidebar)
            .border_r_1()
            .border_color(border)
            .px_3()
            .py_4()
            .child(
                div()
                    .px_3()
                    .pb_5()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("ChromaShift"),
                    )
                    .child(div().text_xs().text_color(muted).child(tf(
                        lang,
                        "app.version",
                        &[("version", APP_VERSION.into())],
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(nav.into_iter().map(|(view, key)| {
                        let active = self.session.view == view;
                        div()
                            .id(SharedString::from(format!("nav-{key}")))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if active {
                                accent.opacity(0.14)
                            } else {
                                rgba(0x00000000)
                            })
                            .text_color(if active { accent } else { text })
                            .hover(|style| style.bg(accent.opacity(0.08)))
                            .child(t(lang, key).to_string())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.session.view = view;
                                cx.notify();
                            }))
                    })),
            )
            .child(div().flex_1())
            .child(
                div()
                    .rounded_lg()
                    .border_1()
                    .border_color(border)
                    .px_3()
                    .py_3()
                    .mb_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t(lang, "app.active")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(active_label(&self.state, lang)),
                    ),
            )
            .child(
                Button::new("reset-all")
                    .label(t(lang, "app.resetAll"))
                    .w_full()
                    .on_click(cx.listener(|this, _, window, cx| {
                        let _ = this.engine.reset_all_displays();
                        this.refresh_from_engine();
                        window.push_notification(t(this.lang(), "toast.resetAll").to_string(), cx);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("bypass")
                    .label(if self.state.bypass {
                        t(lang, "app.resume")
                    } else {
                        t(lang, "app.bypass")
                    })
                    .w_full()
                    .mt_2()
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
            )
    }

    fn render_header(
        &self,
        lang: AppLanguage,
        muted: Rgba,
        text: Rgba,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (title, subtitle) = match self.session.view {
            View::Color => ("color.title", "color.subtitle"),
            View::PerApp => ("perApp.title", "perApp.subtitle"),
            View::Profiles => ("profiles.title", "profiles.subtitle"),
            View::Schedule => ("schedule.title", "schedule.subtitle"),
            View::Keys => ("hotkeys.title", "hotkeys.subtitle"),
            View::Settings => ("settings.title", "settings.subtitle"),
        };
        div()
            .px_8()
            .pt_6()
            .pb_2()
            .flex()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text)
                            .child(t(lang, title)),
                    )
                    .child(div().text_sm().text_color(muted).child(t(lang, subtitle))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("lang-es")
                            .small()
                            .label("ES")
                            .selected(lang == AppLanguage::Es)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let mut config = this.state.config.clone();
                                config.settings.language = AppLanguage::Es;
                                this.persist(config);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("lang-en")
                            .small()
                            .label("EN")
                            .selected(lang == AppLanguage::En)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let mut config = this.state.config.clone();
                                config.settings.language = AppLanguage::En;
                                this.persist(config);
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_color(
        &self,
        lang: AppLanguage,
        card: Rgba,
        border: Rgba,
        muted: Rgba,
        text: Rgba,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let draft = self.session.draft.clone();
        div()
            .flex()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(self.card(card, border, {
                        div()
                            .child(section_title(t(lang, "display.picker"), text))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .mb_3()
                                    .child(t(lang, "display.pickerHint")),
                            )
                            .child(self.render_monitors(lang, border, muted, text, cx))
                    }))
                    .child(self.card(card, border, {
                        let adjustments = draft.clone();
                        let dark = self.dark();
                        div()
                            .child(section_title(t(lang, "color.curve"), text))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .mb_3()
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
                                .h(px(196.)),
                            )
                    })),
            )
            .child(
                div()
                    .w(px(420.))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(self.card(card, border, {
                        div()
                            .flex()
                            .justify_between()
                            .mb_3()
                            .child(section_title(t(lang, "preset.title"), text))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        Button::new("undo")
                                            .small()
                                            .label(t(lang, "history.undo"))
                                            .disabled(self.session.past.is_empty())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.session.undo();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("redo")
                                            .small()
                                            .label(t(lang, "history.redo"))
                                            .disabled(self.session.future.is_empty())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.session.redo();
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(self.render_presets(lang, cx))
                    }))
                    .child(self.card(card, border, self.render_sliders(lang, muted, text, cx))),
            )
    }

    fn render_presets(&self, lang: AppLanguage, cx: &mut Context<Self>) -> impl IntoElement {
        let presets = [
            ("preset.neutral", ColorAdjustments::default()),
            (
                "preset.night",
                ColorAdjustments {
                    brightness: 0.86,
                    temperature: 4200,
                    vibrance: 8.0,
                    ..ColorAdjustments::default()
                },
            ),
            (
                "preset.gaming",
                ColorAdjustments {
                    contrast: 1.12,
                    gamma: 1.05,
                    vibrance: 70.0,
                    ..ColorAdjustments::default()
                },
            ),
            (
                "preset.cinema",
                ColorAdjustments {
                    contrast: 1.08,
                    temperature: 5600,
                    vibrance: 42.0,
                    ..ColorAdjustments::default()
                },
            ),
        ];
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(presets.into_iter().map(|(key, adjustments)| {
                Button::new(SharedString::from(format!("preset-{key}")))
                    .small()
                    .label(t(lang, key))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.session.set_draft(adjustments.clone());
                        cx.notify();
                    }))
            }))
    }

    fn render_monitors(
        &self,
        lang: AppLanguage,
        border: Rgba,
        muted: Rgba,
        text: Rgba,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.state.backend.displays.is_empty() {
            return div().child(t(lang, "display.none")).into_any_element();
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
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
                        let resolution = display_resolution(display);
                        div()
                            .id(SharedString::from(format!("display-{}", display.id)))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .border_1()
                            .border_color(if selected { rgb(0x3b82f6) } else { border })
                            .cursor_pointer()
                            .child(div().text_sm().text_color(text).child(title))
                            .child(div().text_xs().text_color(muted).child(resolution))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.session.select_display(&this.state, &id);
                                cx.notify();
                            }))
                    }),
            )
            .into_any_element()
    }

    fn render_sliders(
        &self,
        lang: AppLanguage,
        muted: Rgba,
        text: Rgba,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let draft = &self.session.draft;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(slider_row(
                t(lang, "color.brightness"),
                format!("{:.0}%", draft.brightness * 100.0),
                &self.sliders.brightness,
                muted,
                text,
            ))
            .child(slider_row(
                t(lang, "color.contrast"),
                format!("{:.0}%", draft.contrast * 100.0),
                &self.sliders.contrast,
                muted,
                text,
            ))
            .child(slider_row(
                t(lang, "color.gamma"),
                format!("{:.2}", draft.gamma),
                &self.sliders.gamma,
                muted,
                text,
            ))
            .child(slider_row(
                t(lang, "color.temperature"),
                format!("{} K", draft.temperature),
                &self.sliders.temperature,
                muted,
                text,
            ))
            .child(slider_row(
                t(lang, "color.vibrance"),
                format!("{:.0}%", draft.vibrance),
                &self.sliders.vibrance,
                muted,
                text,
            ))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t(lang, "color.gain")),
            )
            .child(slider_row(
                t(lang, "color.gainR"),
                format!("{:.0}%", draft.gain_r * 100.0),
                &self.sliders.gain_r,
                muted,
                text,
            ))
            .child(slider_row(
                t(lang, "color.gainG"),
                format!("{:.0}%", draft.gain_g * 100.0),
                &self.sliders.gain_g,
                muted,
                text,
            ))
            .child(slider_row(
                t(lang, "color.gainB"),
                format!("{:.0}%", draft.gain_b * 100.0),
                &self.sliders.gain_b,
                muted,
                text,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_sm().child(t(lang, "color.perChannel")))
                    .child(
                        Switch::new("per-channel")
                            .checked(draft.per_channel_gamma)
                            .on_change(cx.listener(|this, checked, _, cx| {
                                let mut next = this.session.draft.clone();
                                next.per_channel_gamma = *checked;
                                this.session.set_draft(next);
                                cx.notify();
                            })),
                    ),
            )
            .when(draft.per_channel_gamma, |el| {
                el.child(slider_row(
                    t(lang, "color.red"),
                    format!("{:.2}", draft.gamma_r),
                    &self.sliders.gamma_r,
                    muted,
                    text,
                ))
                .child(slider_row(
                    t(lang, "color.green"),
                    format!("{:.2}", draft.gamma_g),
                    &self.sliders.gamma_g,
                    muted,
                    text,
                ))
                .child(slider_row(
                    t(lang, "color.blue"),
                    format!("{:.2}", draft.gamma_b),
                    &self.sliders.gamma_b,
                    muted,
                    text,
                ))
            })
            .child(
                Button::new("neutral")
                    .label(t(lang, "color.resetNeutral"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session.set_draft(ColorAdjustments::default());
                        cx.notify();
                    })),
            )
    }

    fn render_pending(
        &self,
        lang: AppLanguage,
        card: Rgba,
        border: Rgba,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .mx_8()
            .mb_4()
            .px_4()
            .py_3()
            .rounded_lg()
            .bg(card)
            .border_1()
            .border_color(border)
            .flex()
            .items_center()
            .justify_between()
            .child(t(lang, "pending.title"))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("discard")
                            .label(t(lang, "pending.discard"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.session.discard(&this.state);
                                window.push_notification(
                                    t(this.lang(), "toast.discarded").to_string(),
                                    cx,
                                );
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
            )
    }

    fn render_safety(
        &self,
        lang: AppLanguage,
        card: Rgba,
        border: Rgba,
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
            .bg(rgba(0x00000088))
            .child(
                div()
                    .w(px(420.))
                    .p_5()
                    .rounded_xl()
                    .bg(card)
                    .border_1()
                    .border_color(border)
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t(lang, "safety.title")),
                    )
                    .child(div().mt_2().text_sm().child(t(lang, "safety.body")))
                    .child(div().mt_3().text_sm().child(tf(
                        lang,
                        "safety.countdown",
                        &[("seconds", seconds.to_string())],
                    )))
                    .child(
                        div()
                            .mt_4()
                            .flex()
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
        card: Rgba,
        border: Rgba,
        muted: Rgba,
        text: Rgba,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(Input::new(&self.profile_name).w(px(240.)))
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
                self.card(card, border, {
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(text)
                                        .child(name),
                                )
                                .child(div().text_xs().text_color(muted).child(if builtin {
                                    t(lang, "profiles.builtin")
                                } else {
                                    t(lang, "profiles.custom")
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    Button::new(SharedString::from(format!("apply-{id}")))
                                        .small()
                                        .label(t(lang, "profiles.activate"))
                                        .on_click(cx.listener({
                                            let id = id.clone();
                                            move |this, _, _, cx| {
                                                if let Some(profile) =
                                                    this.state.config.profile_by_id(&id)
                                                {
                                                    this.session
                                                        .set_draft(profile.adjustments.clone());
                                                    this.session.view = View::Color;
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
                        )
                })
            }))
    }

    fn render_per_app(
        &self,
        lang: AppLanguage,
        card: Rgba,
        border: Rgba,
        muted: Rgba,
        text: Rgba,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(Input::new(&self.app_exe).w(px(280.)))
                    .child(
                        Button::new("add-app")
                            .primary()
                            .label(t(lang, "perApp.add"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let exe = this.app_exe.read(cx).value().to_string();
                                if exe.trim().is_empty() {
                                    return;
                                }
                                let mut config = this.state.config.clone();
                                config.app_rules.push(AppRule {
                                    id: format!("rule-{}", uuid::Uuid::new_v4()),
                                    executable: exe,
                                    label: String::new(),
                                    enabled: true,
                                    color_mode: AppColorMode::Custom,
                                    profile_id: String::new(),
                                    adjustments: this.session.draft.clone(),
                                });
                                this.persist(config);
                                cx.notify();
                            })),
                    ),
            )
            .when(self.state.config.app_rules.is_empty(), |el| {
                el.child(self.card(card, border, {
                    div()
                        .child(section_title(t(lang, "perApp.emptyTitle"), text))
                        .child(
                            div()
                                .text_sm()
                                .text_color(muted)
                                .child(t(lang, "perApp.emptyBody")),
                        )
                }))
            })
            .children(self.state.config.app_rules.iter().map(|rule| {
                let id = rule.id.clone();
                self.card(card, border, {
                    div()
                        .flex()
                        .justify_between()
                        .child(div().child(rule.executable.clone()).child(
                            div().text_xs().text_color(muted).child(if rule.enabled {
                                t(lang, "perApp.enabled")
                            } else {
                                t(lang, "perApp.disabled")
                            }),
                        ))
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
                        )
                })
            }))
    }

    fn render_schedule(
        &self,
        lang: AppLanguage,
        card: Rgba,
        border: Rgba,
        muted: Rgba,
        text: Rgba,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let schedule = self.state.config.schedule.clone();
        self.card(card, border, {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .child(t(lang, "schedule.enable"))
                        .child(
                            Switch::new("schedule-enable")
                                .checked(schedule.enabled)
                                .on_change(cx.listener(|this, checked, _, cx| {
                                    let mut config = this.state.config.clone();
                                    config.schedule.enabled = *checked;
                                    this.persist(config);
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t(lang, "schedule.nightStart")),
                )
                .child(Input::new(&self.night_start))
                .child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t(lang, "schedule.nightEnd")),
                )
                .child(Input::new(&self.night_end))
                .child(
                    Button::new("save-schedule")
                        .primary()
                        .label(t(lang, "profiles.save"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let mut config = this.state.config.clone();
                            config.schedule.night_start =
                                this.night_start.read(cx).value().to_string();
                            config.schedule.night_end = this.night_end.read(cx).value().to_string();
                            this.persist(config);
                            cx.notify();
                        })),
                )
                .child(div().text_sm().text_color(text).child(
                    match self.state.schedule_period.as_deref() {
                        Some("night") => t(lang, "schedule.periodNight"),
                        Some("day") => t(lang, "schedule.periodDay"),
                        _ => t(lang, "schedule.periodOff"),
                    },
                ))
        })
    }

    fn render_keys(
        &self,
        lang: AppLanguage,
        card: Rgba,
        border: Rgba,
        muted: Rgba,
        text: Rgba,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.card(card, border, {
                div()
                    .child(section_title(t(lang, "shortcuts.title"), text))
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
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
                    )
            }))
            .children(self.state.config.hotkeys.iter().map(|binding| {
                self.card(card, border, {
                    div()
                        .flex()
                        .justify_between()
                        .child(binding.accelerator.clone())
                        .child(div().text_sm().text_color(muted).child(hotkey_label(
                            binding,
                            lang,
                            &self.state,
                        )))
                })
            }))
    }

    fn render_settings(
        &self,
        lang: AppLanguage,
        card: Rgba,
        border: Rgba,
        muted: Rgba,
        text: Rgba,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let settings = self.state.config.settings.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.card(card, border, {
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(section_title(t(lang, "settings.appearance"), text))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("theme-dark")
                                    .label(t(lang, "settings.dark"))
                                    .selected(settings.theme == AppTheme::Dark)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut config = this.state.config.clone();
                                        config.settings.theme = AppTheme::Dark;
                                        this.persist(config);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("theme-light")
                                    .label(t(lang, "settings.light"))
                                    .selected(settings.theme == AppTheme::Light)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut config = this.state.config.clone();
                                        config.settings.theme = AppTheme::Light;
                                        this.persist(config);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(toggle_row(
                        t(lang, "settings.startTitle"),
                        t(lang, "settings.startBody"),
                        "start-win",
                        settings.start_with_windows,
                        muted,
                        cx,
                        |this, checked| {
                            let mut config = this.state.config.clone();
                            config.settings.start_with_windows = checked;
                            this.persist(config);
                        },
                    ))
                    .child(toggle_row(
                        t(lang, "settings.trayTitle"),
                        t(lang, "settings.trayBody"),
                        "min-tray",
                        settings.minimize_to_tray,
                        muted,
                        cx,
                        |this, checked| {
                            let mut config = this.state.config.clone();
                            config.settings.minimize_to_tray = checked;
                            this.persist(config);
                        },
                    ))
                    .child(toggle_row(
                        t(lang, "settings.restoreTitle"),
                        t(lang, "settings.restoreBody"),
                        "restore",
                        settings.restore_on_exit,
                        muted,
                        cx,
                        |this, checked| {
                            let mut config = this.state.config.clone();
                            config.settings.restore_on_exit = checked;
                            this.persist(config);
                        },
                    ))
                    .child(toggle_row(
                        t(lang, "settings.autoTitle"),
                        t(lang, "settings.autoBody"),
                        "auto",
                        settings.auto_switch,
                        muted,
                        cx,
                        |this, checked| {
                            let _ = this.engine.set_auto_switch(checked);
                            this.refresh_from_engine();
                        },
                    ))
            }))
            .child(self.card(card, border, {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_title(t(lang, "backup.title"), text))
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(t(lang, "backup.body")),
                    )
                    .child(
                        div()
                            .flex()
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
                                                    t(this.lang(), "backup.exported").to_string(),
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
                    )
            }))
            .child(self.card(card, border, {
                let status = self.update.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_title(t(lang, "updates.title"), text))
                    .child(div().text_sm().text_color(muted).child(tf(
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
                                    ("version", check.latest_version.clone().unwrap_or_default()),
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
            }))
            .child(self.card(card, border, {
                div()
                    .child(section_title(t(lang, "backend.title"), text))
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
            }))
    }

    fn card(&self, card: Rgba, border: Rgba, child: impl IntoElement) -> impl IntoElement {
        div()
            .p_4()
            .rounded_lg()
            .bg(card)
            .border_1()
            .border_color(border)
            .child(child)
    }
}

#[derive(Clone, Copy)]
struct Palette {
    sidebar: Rgba,
    border: Rgba,
    muted: Rgba,
    text: Rgba,
    accent: Rgba,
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
    muted: Rgba,
    text: Rgba,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .justify_between()
                .child(div().text_sm().text_color(text).child(label.into()))
                .child(div().text_sm().text_color(muted).child(value)),
        )
        .child(Slider::new(state))
}

fn toggle_row(
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
    id: &'static str,
    checked: bool,
    muted: Rgba,
    cx: &mut Context<ChromaApp>,
    on_change: impl Fn(&mut ChromaApp, bool) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .justify_between()
        .items_center()
        .gap_3()
        .child(
            div()
                .child(div().text_sm().child(title.into()))
                .child(div().text_xs().text_color(muted).child(body.into())),
        )
        .child(Switch::new(id).checked(checked).on_change(cx.listener(
            move |this, value, _, cx| {
                on_change(this, *value);
                cx.notify();
            },
        )))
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

fn hotkey_label(
    binding: &chromashift::models::HotkeyBinding,
    lang: AppLanguage,
    state: &RuntimeState,
) -> String {
    match &binding.action {
        chromashift::models::HotkeyAction::ResetDefault => t(lang, "hotkeys.reset"),
        chromashift::models::HotkeyAction::ToggleAutoSwitch => t(lang, "hotkeys.toggle"),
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
