# Security Policy

## Supported versions

Security fixes are released on the latest published version of ChromaShift. Please update before reporting an issue.

| Version | Supported |
| --- | --- |
| latest release | ✅ |
| older releases | ❌ |

## Reporting a vulnerability

Please do **not** open a public issue for security problems. Report them privately through GitHub Security Advisories:

**https://github.com/pgonzaalez/chromashift/security/advisories/new**

Include the affected version, reproduction steps, and the impact you expect. You should receive an acknowledgement within a few days. Please give a reasonable window for a fix before disclosing the issue publicly.

## Security model

- ChromaShift is a per-user Windows application. It installs into `%LOCALAPPDATA%\ChromaShift` and does not request administrator rights.
- **Updates are opt-in.** On launch the app only queries the GitHub Releases API for a newer version. Downloading and installing require an explicit user action in the UI.
- **Installer integrity.** The release workflow publishes a SHA-256 checksum next to every installer (`ChromaShift_<version>_x64-setup.exe.sha256`) and attests the build provenance. ChromaShift refuses to run an installer whose SHA-256 does not match the published checksum.
- **Restricted downloads.** The updater only downloads `.exe` installers and checksum files from `github.com/pgonzaalez/chromashift` releases.
- **No secrets in the repository.** Configuration lives in `%APPDATA%\com.chromashift.app\chromashift.json` on the user's machine and is never uploaded.
- **Dependency hygiene.** `Cargo.lock` is committed and enforced with `--locked` in CI. Dependabot and the CI workflow audit dependencies for known advisories.

## Scope

In scope: the ChromaShift application, installer, update mechanism, and release workflow.

Out of scope: vulnerabilities in third-party GPU drivers, Windows itself, or other installed shell replacements/docks.
