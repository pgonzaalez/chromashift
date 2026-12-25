# ChromaShift

<p align="center">
  <img alt="ChromaShift logo" src="assets/icon.png" width="128" height="128">
</p>

<p>
  <a href="https://github.com/pgonzaalez/chromashift/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/pgonzaalez/chromashift?label=release"></a>
  <a href="https://github.com/pgonzaalez/chromashift/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/pgonzaalez/chromashift/ci.yml?branch=main&label=CI"></a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.100%2B-dea584">
  <img alt="GPUI" src="https://img.shields.io/badge/GPUI-0.3-111111">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows-0078d4">
</p>

ChromaShift is a native Windows utility for per-monitor color. It writes calibrated gamma ramps with Win32 `SetDeviceGammaRamp`, falls back to the Magnification API when Windows 11 ACM/HDR blocks gamma, paints the interface with GPUI, and previews slider changes live before you confirm.

Version 0.5.0 replaces the previous Tauri / WebView / React stack with a single Rust desktop application: GPU-rendered, lightweight, and independent of Node.

## Features

- **Per-monitor LUT control.** Brightness (Brillo), contrast (Contraste), gamma, hue (Matiz), warmth, Digital vibrance, and independent profiles for each connected display.
- **RGB gain and live curve.** Per-channel gain from 50% to 120%, plus a GPU-painted transfer curve that uses the same math as the gamma engine.
- **Live preview and apply.** Sliders and presets preview on the monitor immediately. Confirm saves the look; Discard restores the previous color.
- **15-second safety revert.** Extreme settings open a keep-or-revert countdown so a bad look cannot leave the screen unreadable.
- **Presets and custom profiles.** Built-in Neutral, Gaming / FPS, Night / Reading, and Cinema profiles, plus create, edit, rename, recolor, duplicate, update, and delete for custom looks. Every custom profile can be bound to a shortcut and appears in the tray menu.
- **Any key or mouse button shortcuts.** Bind any keyboard key (with or without modifiers) or mouse button to a profile or action.
- **JSON import and export.** Back up profiles, monitor assignments, per-app rules, and the Day/Night schedule.
- **Day/Night schedule.** Optional automatic switching, including overnight windows that wrap past midnight.
- **System tray.** Quick profile switching, pause/resume, emergency reset, show/hide, and quit.
- **Native GPUI performance.** One Rust binary, no WebView, no JavaScript runtime.

Non-Windows builds use mock displays so the interface, LUT math, and tests can run on Linux. Hardware color changes require Windows.

## Installation

Download the latest Windows installer from GitHub Releases:

**[ChromaShift latest release](https://github.com/pgonzaalez/chromashift/releases/latest)**

The installer is named `ChromaShift_<version>_x64-setup.exe` (for example `ChromaShift_0.10.0_x64-setup.exe`). It installs per user, adds Start Menu and desktop shortcuts, writes `GdiIcmGammaRange` when privileges allow, and does not require a separate runtime. Every release also publishes a matching `.sha256` checksum, which the in-app updater verifies before installing.

### Build from source

Requirements:

- Rust 1.100.1 or later
- Windows 10/11 with the MSVC toolchain for a real gamma backend
- Linux development packages for GPUI, listed in `.github/workflows/ci.yml`

```bash
cargo build --release
```

On Windows the binary is `target\release\chromashift.exe`. On Linux the same command builds the preview app with stub monitors.

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

## Architecture

| Layer | Technology |
| --- | --- |
| Application | Pure Rust, GPUI Kit 1.0 (`gpui` 0.3) |
| Color engine | Win32 `SetDeviceGammaRamp` / `GetDeviceGammaRamp`, with Magnification API fallback |
| GPU saturation | NVIDIA NVAPI and AMD ADL, loaded at runtime |
| Tray and shortcuts | `tray-icon`, `global-hotkey`, and a Windows low-level keyboard/mouse input hook |
| Persistence | JSON in `%APPDATA%\com.chromashift.app\chromashift.json` |
| Installer | NSIS, `ChromaShift_${VERSION}_x64-setup.exe` |

The Windows backend enumerates monitors, captures the original ramps, and writes a 256-entry curve per channel. Linux and tests use an in-memory stub with two mock displays.

## Keyboard shortcuts and safety

| Shortcut | Action |
| --- | --- |
| `Ctrl+Z` | Undo the draft |
| `Ctrl+Y` / `Ctrl+Shift+Z` | Redo the draft |
| `Enter` | Confirm and apply |
| `Esc` | Discard the draft |
| `Ctrl+Alt+0` | Restore desktop color |
| `Ctrl+Alt+1` | Gaming / FPS |
| `Ctrl+Alt+2` | Night / Reading |
| `Ctrl+Alt+3` | Cinema |
| `Ctrl+Alt+P` | Pause or resume automatic switching |

**Emergency reset.** Use **Neutro en todas** / **Neutral on all** in the sidebar, or **Reset all displays** in the tray, to write a neutral ramp to every monitor.

**15-second auto-revert.** If an applied look is extreme (very low brightness, crushed contrast or gamma, extreme RGB gain, or a harsh color temperature), ChromaShift asks you to keep it. If you do nothing, the previous color returns after 15 seconds.

The interface defaults to Spanish and can be switched to English. Dark and Light themes, launch on startup, and updates are in Settings. On launch ChromaShift checks GitHub Releases in the background; when a newer version exists, a banner offers to install it. Nothing is downloaded or installed until you press the install button, and the downloaded installer is verified against the release SHA-256 checksum before it runs. The automatic launch check can be turned off in Settings.

## Security and contributing

- [DESIGN.md](DESIGN.md) documents the color tokens, typography, components, and motion system.
- [SECURITY.md](SECURITY.md) explains how to report vulnerabilities privately and summarizes the security model.
- [CONTRIBUTING.md](CONTRIBUTING.md) lists the required checks and project guidelines.
- Only human contributors are credited; do not add AI/assistant co-author or generated-by attribution to commits, pull requests, or releases.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) applies to all community spaces.

## License

This repository does not currently include a license file. All rights remain with the copyright holder unless a license is added later.
