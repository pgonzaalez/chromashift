# Contributing to ChromaShift

Thanks for helping improve ChromaShift. This document describes the local workflow and quality bar.

## Requirements

- Rust 1.100.1 (see `rust-toolchain.toml`)
- Windows 10/11 with the MSVC toolchain for the real gamma backend
- NSIS only if you want to build the installer locally (`packaging/build-installer.ps1` installs it with Chocolatey when missing)
- Linux development packages listed in `.github/workflows/ci.yml` for non-Windows preview builds

## Development

```bash
git clone https://github.com/pgonzaalez/chromashift.git
cd chromashift
cargo build
cargo run
```

On Linux, ChromaShift uses mock displays so the UI, LUT math, and tests run without Windows.

## Checks before opening a pull request

Run the same checks as CI:

```bash
cargo fmt --all -- --check
cargo clippy --locked --lib --bins -- -D warnings
cargo test --locked --lib
```

On Windows, also verify the installer path when packaging or update logic changes:

```powershell
pwsh -File packaging\build-installer.ps1
```

## Guidelines

- Keep pull requests focused. Describe the user-visible change and any security impact.
- Add or update unit tests for logic changes (color math, profiles, updater, config, shell integration).
- Never commit secrets, tokens, signing keys, or personal paths.
- Credit only human contributors: do not add AI/assistant co-author trailers or generated-by lines to commits, pull requests, or release notes.
- Update `README.md` or `SECURITY.md` when behavior or the security model changes.
- Releases are cut by pushing a `vMAJOR.MINOR.PATCH` tag that matches `Cargo.toml`; do not change versions in unrelated pull requests.
- Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md), not in public issues or pull requests.

## Commit and PR style

- Use clear, imperative commit messages (for example `Fix tray menu profile refresh`).
- Fill in the pull request template, including the checklist.
- By contributing, you agree that your contributions are licensed under the project's terms.
