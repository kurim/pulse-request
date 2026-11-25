# Working rules

- **Every change bumps the version and adds a changelog entry.** Versioning is calendar-based `YEAR.MONTH.PATCH` (e.g. `2026.11.3`, no leading zeros). Same month: PATCH + 1. New month: `YEAR.MONTH.0`.
- Bump the version in all of: root `Cargo.toml` (`[workspace.package]`), `package.json`, `package-lock.json` (two places), `src-tauri/tauri.conf.json`, and the three `pulse-*` entries in `Cargo.lock`.
- Add the change under `## [Unreleased]` in `CHANGELOG.md` ([Keep a Changelog](https://keepachangelog.com/en/1.1.0/): Added / Changed / Deprecated / Removed / Fixed / Security), then rename that section to the new version and date when bumping, and leave an empty `## [Unreleased]` on top. `CHANGELOG.md` is shown in the app (info button next to Settings), so keep entries user-readable.
- Installer is the custom `installer/` crate (egui; the app exe is embedded via `PULSE_PAYLOAD`, built by `scripts/build-setup.ps1`), not a Tauri bundle (`bundle.active` is false). The in-app updater runs it as `/P /UPDATE`. MSI would reject `2026` as a major version (limit 255), so do not add an MSI target without a different scheme.
