# ChromaShift Design System

ChromaShift is a color-calibration tool, so the interface itself stays neutral: deep charcoal chrome, slate surfaces, thin Lucide line icons, and one restrained electric-blue accent. The controls should disappear into the task of judging color, while exact values stay precise and readable.

The system is implemented in [`src/ui/theme.rs`](src/ui/theme.rs) (tokens and component theme), [`src/ui/app.rs`](src/ui/app.rs) (components and layouts), and [`src/ui/curve.rs`](src/ui/curve.rs) (transfer-curve plot).

## Visual direction

- Native dark mode is the default so the app chrome does not bias color perception.
- One background color spans the title bar, toolbar, and workspace: `#121214` in dark mode.
- Cards sit one step above the canvas with a 1px border instead of strong elevation or shadows.
- Color appears in the content (profile accents, RGB gain, transfer curve, temperature fill) and in one soft electric-blue interaction accent.
- Line icons come from the bundled Lucide icon set (`gpui-kit-assets`), drawn at 13–22px.
- Type is Inter, bundled in `assets/fonts/Inter.ttf` under the SIL Open Font License (`assets/fonts/OFL.txt`), with tabular numerals (`tnum`) for exact values.

## Color tokens

Exact values live in `Palette::from_theme` in [`src/ui/theme.rs`](src/ui/theme.rs).

| Token | Dark | Light | Use |
| --- | --- | --- | --- |
| `canvas` | `#121214` | `#F2F2F7` | Window, title bar, toolbar, workspace background |
| `card` | `#1C1C1F` | `#FFFFFF` | Cards, profile rows, inputs-on-card, info banners |
| `card_alt` | `#26262A` | `#E9E9EE` | Selected/hovered cards, secondary buttons |
| `track` | `#202024` | `#ECECF1` | Segmented tracks, inset controls |
| `segment` | `#2C2C31` | `#FFFFFF` | Active nav/segment pills, keycaps |
| `segment_border` | `#3B3B43` | `#00000026` | Active keycaps and segment outlines |
| `border` | `#2C2C30` | `#D6D6DC` | Card, input, and control borders |
| `hairline` | `#2C2C30` | `#E4E4EA` | Dividers inside cards |
| `text` | `#F5F5F7` | `#1C1C1E` | Primary text and values |
| `muted` | `#8E8E96` | `#6C6C73` | Supporting copy, labels, inactive icons |
| `accent` | `#5B9DFF` | `#0A6CFF` | Focus, selected states, slider fill, toggle on |
| `accent_ink` | `#0A1322` | `#FFFFFF` | Text/icons on solid accent backgrounds |
| `accent_soft` | `#5B9DFF29` | `#0A6CFF1F` | Selected/active tinted backgrounds |
| `danger` | `#FF625A` | `#FF3B30` | Bypass, destructive actions, errors |

Interaction tokens such as `hover` use translucent white in dark mode and translucent black in light mode so hover states adapt to the surface underneath. The native Windows title bar uses `window_caption_colors` to match `canvas` and `text` exactly, including the immersive dark-mode flag.

Content accents (RGB channels, transfer curve, preset swatches) are intentionally separate from the UI accent: red `#FF625A`, green `#30D158`, blue `#5B9DFF`, warm `#FF9F0A`, cool `#64D2FF`, purple `#BF5AF2`.

## Typography

| Role | Style |
| --- | --- |
| Page title | Inter 24px semibold (`text_2xl`) |
| Section title | Inter 12px medium uppercase, muted (`text_xs`) |
| Row title / label | Inter 14px medium (`text_sm`) |
| Body / helper copy | Inter 13–14px regular, muted (`text_sm` / `text_xs`) |
| Numeric value | Inter 14px medium, tabular numerals (`font_features(tnum)`) |
| Keycap | Inter 12px semibold, tabular numerals |

`Theme.font_family` is set to `Inter` and `Theme.font_size` to `14px`. `tabular_nums()` in [`src/ui/app.rs`](src/ui/app.rs) returns the OpenType feature list used for slider values, profile counts, version strings, countdowns, and keycaps so digits do not shift while dragging.

## Layout and shape

- Spacing follows a 4px grid: 8px inside compact controls, 12–16px in cards, 20px between page sections.
- Content column is centered with `max-width: 860px`; the window opens at 1120×740.
- Responsive breakpoints: compact toolbar under 980px, stacked curve/controls layout under 820px; the window minimum is 720×520.
- Radii: controls and buttons `10px`, segments and inner pills full round, cards `14px`, grouped surfaces and dialogs `16px`.
- Borders are always 1px; elevation is reserved for popovers and the safety dialog (`shadow_lg`).

## Components

### Top bar

A full-width 58px bar on the canvas color (no divider line). Left: app logo and `ChromaShift` wordmark. Center: a rounded nav track with Lucide icons (Palette, Layers, Keyboard, Settings) and a raised active segment. Right: theme toggle pill and ES/EN segmented control.

### Cards

`grouped_card` is the base surface: radius 16px, `card` background, 1px `border`. `section_block` adds an uppercase muted label above the card. Dividers use `hairline` with horizontal insets.

### Sliders

Each row shows the control name on the left and the exact current value on the right in tabular numerals, with the slider beneath. The track is 6px high with a 16px thumb; the filled portion uses the slider color (accent blue, temperature gradient, or RGB channel). Values update during drag and the monitor previews changes live. Hover and keyboard focus draw an expanding ring around the thumb.

### Toggles and segmented controls

Switches use the accent color when on and a neutral track when off, with a white thumb and short 110–170ms motion. Segmented controls (language, theme, nav) sit on a `track` pill with a raised `segment` for the active choice.

### Buttons and pills

- **Primary:** solid accent fill with `accent_ink` text and icon; used once per view for the main action.
- **Default / secondary:** `card_alt` fill, 1px border, text foreground.
- **Ghost:** transparent with hover tint; used for undo/redo and profile row actions.
- **Danger:** danger tint for bypass state and destructive actions.
- **Status pills:** neutral `card` surface with a colored dot (accent when active, danger when bypassed).
- **Keycaps:** `segment` surface with `segment_border`, semibold tabular labels.

### Icons

All icons are thin-stroke Lucide glyphs from `gpui-kit-assets`: Palette, Layers, Keyboard, Settings, Monitor, Play, Pause, RotateCcw, Undo2, Redo2, Save, Pencil, Copy, Trash, Plus, Check, Info, Download, Upload, RefreshCw, Sun, Moon, ChevronDown. Sizes are 13–14px inside compact controls, 15–18px in banners and row buttons, 22px in empty states.

## Motion

Motion tokens are defined in the GPUI Kit theme and tuned in `apply_theme`:

| Token | Duration | Use |
| --- | --- | --- |
| `duration_fast` | 110ms | Hover rings, button state changes |
| `duration_normal` | 170ms | Switch and segment transitions |
| `duration_slow` | 260ms | Larger surface transitions |

Easing comes from the default GPUI Kit curves (enter ease-out, exit ease-in, move standard). Motion is limited to feedback: no looping decoration and no animation that competes with color changes.

## Accessibility

- Text color contrast is checked against `canvas` and `card` in both themes.
- Focus rings use `accent`; controls keep keyboard tab stops and labels via `accessibility_label`.
- State is never communicated by color alone: selected items also carry a check icon or raised segment, and bypass shows both a danger color and text.
- Tabular numerals and right-aligned values keep measurements stable during keyboard and pointer adjustment.
- Reduced-motion support follows the platform; motion tokens are short enough that disabling them leaves the interface fully understandable.
