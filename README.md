# ChromaShift

ChromaShift is a Windows desktop app that applies color profiles automatically when you switch applications, or on demand with global hotkeys. It is built with Tauri v2 (Rust backend, React + TypeScript + Tailwind CSS frontend).

On Windows it can:

- Adjust brightness, contrast, gamma (overall or per-channel), RGB gain, and color temperature through Win32 `SetDeviceGammaRamp` / `GetDeviceGammaRamp` on the selected display only
- Raise GPU digital vibrance / saturation through NVIDIA NVAPI (`NvAPI_SetDVCLevel` / `NvAPI_GetDVCInfo`) and AMD ADL (`ADL_Display_Color_Set`), loaded at runtime from `nvapi64.dll` and `atiadlxx.dll`
- Watch the foreground executable and apply that app's own colors, or a saved profile such as Neutral, Gaming / FPS, Night / Reading, and Cinema. Switching to any other app restores the desktop color unless that app has an active rule of its own
- Register global shortcuts, live in the system tray, and persist configuration as JSON in the app config directory
- Switch the whole interface between Spanish and English without restarting. The choice is stored as `language` (`es` by default, or `en`) together with `theme` (`dark` or `light`)
- Keep a visual multi-monitor picker, a live before/after preview, an RGB LUT curve, and an explicit Confirm & Apply step so sliders and presets never write gamma until the user confirms
- Keep an independent color profile on each connected monitor, with a 15-second keep-or-revert guard after extreme applies
- Save custom profiles, import or export a JSON backup, and optionally run a Day/Night schedule
- Pause the filter from the tray, reset every display to neutral, and restore original gamma ramps on exit when that setting is enabled
- Check GitHub Releases for a newer version on startup and from Settings, then open the Windows installer download in the browser
- Install as a normal Windows desktop app (NSIS `.exe` and MSI), keep a single running instance, and apply signed in-app updates from GitHub Releases when updater signing is configured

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

The Vite dev server listens on `http://localhost:1420`. Launching ChromaShift again focuses the existing window. Closing the window hides the app to the tray when **Minimize to tray when closing** is enabled; use the tray menu or the Quit button to exit and restore the original gamma/vibrance when that setting is enabled.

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

Unit tests cover LUT curve math, color-temperature conversion, JSON config persistence, profile matching, hotkey accelerator parsing, and updater public-key detection. They run on Linux because the Windows APIs are behind `cfg(windows)` with stub implementations elsewhere.

## Windows build

On a Windows machine with the MSVC toolchain:

```bash
npm install
npm run tauri build
```

The NSIS installer (`*-setup.exe`) and MSI package are written under `src-tauri/target/release/bundle/`. The installer adds Start Menu and desktop shortcuts.

Day-to-day CI builds do **not** require updater signing keys. Signed updater artifacts are produced only by the release workflow.

## Signed auto-updates (one-time setup)

ChromaShift queries `https://api.github.com/repos/pgonzaalez/chromashift/releases/latest` shortly after startup and from **Settings → Check for updates**. A newer tag shows a badge on Settings and a download card for the Windows `.exe`. Offline, rate-limit, and 404 responses stay quiet. Signed Tauri updater artifacts remain optional: until the signing key is configured, in-place install is unused and the GitHub check still works.

1. Generate a Tauri updater keypair (keep the private key secret):

```bash
npm run tauri signer generate -- -w ~/.tauri/chromashift.key
```

This writes `~/.tauri/chromashift.key` (private) and `~/.tauri/chromashift.key.pub` (public).

2. Put the **public** key contents into `src-tauri/tauri.conf.json`:

```json
"plugins": {
  "updater": {
    "pubkey": "PASTE_THE_CONTENTS_OF_chromashift.key.pub_HERE",
    "endpoints": [
      "https://github.com/pgonzaalez/chromashift/releases/latest/download/latest.json"
    ]
  }
}
```

Replace the placeholder value `REPLACE_WITH_TAURI_UPDATER_PUBLIC_KEY`. The public key is safe to commit.

3. In the GitHub repository, open **Settings → Secrets and variables → Actions** and add:

| Secret | Value |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | Full contents of `chromashift.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Key password, or an empty secret if the key has no password |

4. Bump the version in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and `src-tauri/tauri.conf.json`, commit, then tag and push:

```bash
git tag v0.2.0
git push origin v0.2.0
```

`.github/workflows/release.yml` builds the Windows installers, signs the updater artifacts (`.sig`), uploads `latest.json`, and publishes the GitHub Release. Installed copies then download and apply the update in place and relaunch.

If the private key is lost, already-installed copies cannot verify future updates. Store it in a password manager as well as GitHub Secrets.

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

**Por aplicación** stores a color directly on an executable (`cs2.exe` or a full path), or points that executable at an existing profile. Each entry can be switched off, reset to neutral, or deleted. The watcher applies it only while that executable is the foreground window. Any other app falls back to the desktop profile unless it has its own enabled rule. The interface language defaults to Spanish (`settings.language`: `"es"` or `"en"`).

## Project layout

```
src/                 React UI
src-tauri/src/       Rust backend
  lut.rs             Gamma ramp / LUT math
  color_temp.rs      Kelvin to RGB multipliers
  matching.rs        Executable → per-app color rules
  config.rs          JSON persistence
  updater.rs         Updater public-key detection
  platform/          Win32 / NVAPI / ADL backends and non-Windows stubs
.github/workflows/   CI tests/build and tagged Windows releases
```

## CI

GitHub Actions runs frontend typecheck/build and `cargo test` on Ubuntu, then builds the Windows Tauri installers on `windows-latest`. Pushing a `v*` tag runs the release workflow.
