# ChromaShift

ChromaShift is a Windows desktop app that applies color profiles automatically when you switch applications, or on demand with global hotkeys. It is built with Tauri v2 (Rust backend, React + TypeScript + Tailwind CSS frontend).

On Windows it can:

- Adjust brightness, contrast, gamma (overall or per-channel), and color temperature through Win32 `SetDeviceGammaRamp` / `GetDeviceGammaRamp` on every connected display
- Raise GPU digital vibrance / saturation through NVIDIA NVAPI (`NvAPI_SetDVCLevel` / `NvAPI_GetDVCInfo`) and AMD ADL (`ADL_Display_Color_Set`), loaded at runtime from `nvapi64.dll` and `atiadlxx.dll`
- Watch the foreground executable and switch named profiles such as Default, Gaming / FPS, Night / Reading, and Cinema
- Register global shortcuts, live in the system tray, and persist configuration as JSON in the app config directory

Non-Windows builds compile against stub backends so the UI, config, LUT math, and tests can be developed on Linux or macOS. Hardware color changes require Windows.

## Requirements

- Node.js 20+
- Rust stable (1.94+ recommended for current Tauri plugins)
- Windows 10/11 for the real gamma, vibrance, tray, and foreground-watcher backends
- For Linux development builds: WebKitGTK 4.1 and the usual [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

## Setup

```bash
npm install
```

## Development

```bash
npm run tauri dev
```

The Vite dev server listens on `http://localhost:1420`. Closing the window hides ChromaShift to the tray; use the tray menu or the Quit button to exit and restore the original gamma/vibrance when that setting is enabled.

## Frontend checks

```bash
npm run typecheck
npm run build
```

## Rust checks

```bash
cd src-tauri
cargo test
cargo clippy --all-targets -- -D warnings
```

Unit tests cover LUT curve math, color-temperature conversion, JSON config persistence, profile matching, and hotkey accelerator parsing. They run on Linux because the Windows APIs are behind `cfg(windows)` with stub implementations elsewhere.

## Windows build

On a Windows machine with the MSVC toolchain:

```bash
npm install
npm run tauri build
```

The installer and executable are written under `src-tauri/target/release/bundle/`.

## Configuration

ChromaShift stores `chromashift.json` in the Tauri app config directory:

- Windows: `%APPDATA%\com.chromashift.app\chromashift.json`
- Linux (dev stub): `~/.config/com.chromashift.app/chromashift.json`

Default hotkeys:

| Shortcut | Action |
| --- | --- |
| `Ctrl+Alt+0` | Reset to Default |
| `Ctrl+Alt+1` | Gaming / FPS |
| `Ctrl+Alt+2` | Night / Reading |
| `Ctrl+Alt+3` | Cinema |
| `Ctrl+Alt+P` | Pause / resume automatic switching |

Bind executables by file name (`cs2.exe`) or full path. Unbound apps fall back to the Default profile.

## Project layout

```
src/                 React UI
src-tauri/src/       Rust backend
  lut.rs             Gamma ramp / LUT math
  color_temp.rs      Kelvin to RGB multipliers
  matching.rs        Executable → profile rules
  config.rs          JSON persistence
  platform/          Win32 / NVAPI / ADL backends and non-Windows stubs
.github/workflows/   CI: Linux tests + Windows Tauri build
```

## CI

GitHub Actions runs frontend typecheck/build and `cargo test` on Ubuntu, then builds the Windows Tauri binary on `windows-latest`.
