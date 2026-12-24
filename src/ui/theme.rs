use chromashift::models::AppTheme;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Rgba,
    pub sidebar: Rgba,
    pub card: Rgba,
    pub card_alt: Rgba,
    pub track: Rgba,
    pub segment: Rgba,
    pub segment_border: Rgba,
    pub hover: Rgba,
    pub border: Rgba,
    pub hairline: Rgba,
    pub muted: Rgba,
    pub text: Rgba,
    pub accent: Rgba,
    pub accent_ink: Rgba,
    pub accent_soft: Rgba,
    pub fill: Rgba,
    pub thumb: Rgba,
    pub danger: Rgba,
}

impl Palette {
    pub fn from_theme(theme: AppTheme) -> Self {
        if theme == AppTheme::Light {
            Self {
                canvas: rgb(0xF2F2F7),
                sidebar: rgb(0xFFFFFF),
                card: rgb(0xFFFFFF),
                card_alt: rgb(0xE9E9EE),
                track: rgb(0xECECF1),
                segment: rgb(0xFFFFFF),
                segment_border: rgba(0x00000026),
                hover: rgba(0x0000000D),
                border: rgb(0xD6D6DC),
                hairline: rgb(0xE4E4EA),
                muted: rgb(0x6C6C73),
                text: rgb(0x1C1C1E),
                accent: rgb(0x0A6CFF),
                accent_ink: rgb(0xFFFFFF),
                accent_soft: rgba(0x0A6CFF1F),
                fill: rgb(0x0A6CFF),
                thumb: rgb(0xFFFFFF),
                danger: rgb(0xFF3B30),
            }
        } else {
            Self {
                canvas: rgb(0x121214),
                sidebar: rgb(0x1C1C1F),
                card: rgb(0x1C1C1F),
                card_alt: rgb(0x26262A),
                track: rgb(0x202024),
                segment: rgb(0x2C2C31),
                segment_border: rgb(0x3B3B43),
                hover: rgba(0xFFFFFF0F),
                border: rgb(0x2C2C30),
                hairline: rgb(0x2C2C30),
                muted: rgb(0x8E8E96),
                text: rgb(0xF5F5F7),
                accent: rgb(0x5B9DFF),
                accent_ink: rgb(0x0A1322),
                accent_soft: rgba(0x5B9DFF29),
                fill: rgb(0x5B9DFF),
                thumb: rgb(0xF5F5F7),
                danger: rgb(0xFF625A),
            }
        }
    }
}

/// Caption and caption-text colors (`0xRRGGBB`) for the native title bar.
/// They match the app's single background and text colors so the caption,
/// toolbar, and workspace read as one continuous surface.
pub fn window_caption_colors(theme: AppTheme) -> (u32, u32) {
    if theme == AppTheme::Light {
        (0xF2F2F7, 0x1C1C1E)
    } else {
        (0x121214, 0xF5F5F7)
    }
}

pub fn apply_theme(theme: AppTheme, cx: &mut App) {
    let dark = theme != AppTheme::Light;
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    let palette = Palette::from_theme(theme);
    Theme::update(cx, |current| {
        current.radius = px(10.);
        current.radius_lg = px(16.);
        current.font_family = "Inter".into();
        current.font_size = px(14.);
        current.motion.duration_fast = std::time::Duration::from_millis(110);
        current.motion.duration_normal = std::time::Duration::from_millis(170);
        current.motion.duration_slow = std::time::Duration::from_millis(260);
        current.colors.background = palette.canvas.into();
        current.colors.foreground = palette.text.into();
        current.colors.border = palette.border.into();
        current.colors.muted = palette.card_alt.into();
        current.colors.muted_foreground = palette.muted.into();
        current.colors.primary = palette.accent.into();
        current.colors.primary_hover = palette.accent.opacity(0.88).into();
        current.colors.primary_active = palette.accent.opacity(0.76).into();
        current.colors.primary_foreground = palette.accent_ink.into();
        current.colors.button_primary = palette.accent.into();
        current.colors.button_primary_hover = palette.accent.opacity(0.88).into();
        current.colors.button_primary_active = palette.accent.opacity(0.76).into();
        current.colors.button_primary_foreground = palette.accent_ink.into();
        current.colors.button = palette.card_alt.into();
        current.colors.button_hover = palette.segment.into();
        current.colors.button_active = palette.segment_border.into();
        current.colors.button_foreground = palette.text.into();
        current.colors.secondary = palette.card_alt.into();
        current.colors.secondary_foreground = palette.text.into();
        current.colors.accent = palette.accent_soft.into();
        current.colors.accent_foreground = palette.accent.into();
        current.colors.sidebar = palette.sidebar.into();
        current.colors.sidebar_foreground = palette.text.into();
        current.colors.sidebar_border = palette.border.into();
        current.colors.sidebar_accent = palette.accent_soft.into();
        current.colors.sidebar_accent_foreground = palette.accent.into();
        current.colors.slider_bar = palette.fill.into();
        current.colors.slider_thumb = palette.thumb.into();
        current.colors.switch = palette.accent.into();
        current.colors.switch_thumb = palette.thumb.into();
        current.colors.input = palette.canvas.into();
        current.colors.caret = palette.accent.into();
        current.colors.selection = palette.accent_soft.into();
        current.colors.ring = palette.accent.into();
        current.colors.scrollbar = palette.canvas.into();
        current.colors.scrollbar_thumb = palette.segment_border.into();
        current.colors.scrollbar_thumb_hover = palette.muted.into();
        current.colors.tab = palette.track.into();
        current.colors.tab_active = palette.segment.into();
        current.colors.tab_foreground = palette.muted.into();
        current.colors.tab_active_foreground = palette.text.into();
        current.colors.popover = palette.sidebar.into();
        current.colors.popover_foreground = palette.text.into();
        current.colors.danger = palette.danger.into();
    });
}

pub fn window_size_for_display(cx: &App) -> Size<Pixels> {
    let mut width = px(1120.);
    let mut height = px(740.);
    if let Some(display) = cx.primary_display() {
        let visible = display.visible_bounds().size;
        width = width.min(visible.width * 0.94).max(px(640.));
        height = height.min(visible.height * 0.92).max(px(500.));
        width = width.min(visible.width);
        height = height.min(visible.height);
    }
    size(width, height)
}

pub fn minimum_window_size(cx: &App) -> Size<Pixels> {
    let mut width = px(720.);
    let mut height = px(520.);
    if let Some(display) = cx.primary_display() {
        let visible = display.visible_bounds().size;
        width = width.min(visible.width * 0.9).max(px(560.));
        height = height.min(visible.height * 0.88).max(px(460.));
        width = width.min(visible.width);
        height = height.min(visible.height);
    }
    size(width, height)
}
