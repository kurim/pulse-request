# Changelog

All notable changes to PulseRequest are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Versions follow calendar versioning `YEAR.MONTH.PATCH` (e.g. `2026.11.3`): the year and month of the release, plus a patch counter that starts at 0 each month and goes up with every change. No leading zeros, so the version stays valid semver for Cargo, npm and Tauri.

## [Unreleased]

## [2026.12.7] - 2026-12-14

### Security
- Updated `serde_json` and `url` to patched versions (fixes stack overflow on untrusted JSON input and on nested `blob:` URLs).
- Updated the RSA library behind `pm.crypto.rsaSignSha256` to 0.10 (fixes the "Marvin" timing side-channel advisory). Signatures stay identical.

## [2026.12.6] - 2026-12-14

### Fixed
- `{{variables}}` in the raw/JSON body and in GraphQL query and variables are now highlighted (green = defined, red = unknown) and show their value on hover, like in the URL bar. They were already substituted when sending.

## [2026.12.5] - 2026-12-11

### Fixed
- `{{variables}}` in the value fields of Params, Headers and Body tables are now highlighted (green = defined, red = unknown) and show their current value on hover, just like in the URL bar.

## [2026.12.4] - 2026-12-01

### Fixed
- Fixed the build failing with a Tauri version mismatch: the frontend Tauri packages are now on the same version (2.13) as the Rust side.

## [2026.12.3] - 2026-12-01

### Security
- Updated Tauri and its Linux GUI libraries (glib 0.18 → 0.22), which fixes the glib `VariantStrIter` soundness advisory (Dependabot alert #1). Windows builds were not affected.

## [2026.12.2] - 2026-12-01

### Changed
- Faster automated checks: lint, tests and the frontend check now run in parallel, outdated runs are cancelled on new pushes, and documentation-only changes skip the build.

## [2026.12.1] - 2026-12-01

### Fixed
- Typing in the URL field (and other editor fields) now writes left to right again; the previous fix made new characters appear to the left of the cursor.

## [2026.12.0] - 2026-12-01

### Fixed
- Typing in the middle of the URL (or any other editor field) no longer makes the cursor jump to the start after the first character.

## [2026.11.39] - 2026-11-26

### Fixed
- Setup: text and checkboxes were too dark; they now use the light app color. The setup window shows the PulseRequest icon instead of a generic one.
- Setup: copying the app files is retried for a few seconds when the folder is still locked (e.g. right after removing an old NSIS installation), which could make the first attempt fail.

## [2026.11.38] - 2026-11-26

### Fixed
- Setup: the setup window crashed right at startup ("No wgpu backend feature ... was enabled") because the graphics backend was missing in the build. It is included now. If the window still cannot open, the setup tries a second graphics mode and otherwise shows an error message instead of closing silently.

## [2026.11.37] - 2026-11-25

### Changed
- New installer: PulseRequest now ships its own small setup program (modern window in the app colors) instead of the NSIS installer. It installs for your user only, without administrator rights, adds a Start menu entry and shows up in the Windows app list for uninstalling. Missing WebView2 is downloaded automatically.
- An existing installation is replaced automatically on the first update or setup run; your collections and settings are kept. In-app updates keep working and are still signature-checked.

## [2026.11.36] - 2026-11-25

### Fixed
- HTTPS requests now trust the certificates in the Windows certificate store, so company or antivirus root CAs (e.g. "UnknownIssuer" errors) work like in the browser.
- Internal: added automated tests that make sure shared `.pulse.json` bundles contain no passwords or tokens without an export password, and that password-protected bundles import back unchanged. No change in behavior.
 
## [2026.11.35] - 2026-11-25

### Changed
- Network errors now show the full cause (e.g. DNS, TLS/certificate, connection refused, proxy, timeout) plus a short hint, instead of only "error sending request for url".
- Search bar in editors: the search field is now as tall as the buttons (it was too small before), and the buttons use the same style as the Send button.
- The search bar is translated into German when the app language is German.
- 
## [2026.11.34] - 2026-11-24

### Fixed
- Search bar in editors: the search field now has the same height as the buttons, and the close button sits vertically centered in the bar without the large round background.

## [2026.11.32] - 2026-11-24

### Changed
- The search bar in editors now matches the app design: input and buttons have the same height and rounded corners, and the close button is centered with a proper icon.

## [2026.11.31] - 2026-11-24

### Added
- The warning for files outside the workspace folder now has a "Don't ask again" checkbox. It applies to the current environment only; Settings lists these environments and can reset them.

### Changed
- The warning shows the file path without the Windows `\\?\` prefix.

## [2026.11.30] - 2026-11-23

### Changed
- Internal cleanup: bundle import and export moved into their own module. No change in behavior.

## [2026.11.29] - 2026-11-23

### Fixed
- The warning for files outside the workspace folder also applies when the workspace folder itself cannot be found (e.g. an unplugged drive).
- A save that failed (e.g. a locked file) is kept and retried on the next edit or when closing the window, instead of being dropped.

## [2026.11.28] - 2026-11-23

### Fixed
- Files used as binary body or form-data file field are now covered by the warning too: sending a file from outside the workspace folder asks for confirmation first.
- If the keychain is unavailable on first start, the master-password dialog opens next to the error, so the app can still be started.
- Closing the window now stays open (and shows the error) if the last edits could not be saved.
- A response of exactly 20 MB is no longer marked "truncated".

## [2026.11.27] - 2026-11-23

### Changed
- Editing in large collections is smoother: typing no longer copies the whole collection on every keystroke, and saving one request no longer reads all request files.

## [2026.11.26] - 2026-11-23

### Fixed
- When an import file is neither a valid OpenAPI spec nor a valid Postman collection, the error message now mentions both.

## [2026.11.25] - 2026-11-23

### Added
- Responses larger than 20 MB are cut off and marked "truncated" instead of using up memory.
- Sending a request whose file variable points outside the workspace folder now asks for confirmation first.

### Changed
- Secret variables and the workspace key are stored in the keychain under a random workspace id (file `.pulse-id`), so moving or renaming the workspace folder no longer makes them disappear. Existing entries are migrated automatically.
- The console now shows exactly the URL and form body that are sent (e.g. `a%26b` instead of `a&b`).

### Fixed
- Edits made less than a second before closing the window are saved now.
- Workspace files are written to a temporary file first and then renamed, so a crash cannot leave a half-written file.
- Deleting a secret or renaming/deleting an environment or variable also removes its keychain entries (including long values), and moving to a password vault clears the old ones.

## [2026.11.24] - 2026-11-23

### Fixed
- Saving environments no longer deletes the existing ones first: if one file cannot be written (virus scanner, full disk), the others stay.
- OAuth 2.0 login: providers that send the refresh token only once (e.g. Google) no longer require "Get token" again after an hour.
- If the keychain key cannot be created on first start, the app now shows an error instead of silently saving credentials in plain text.
- Imported Postman URLs with escaped characters (e.g. `%20`) are no longer encoded twice when sent.
- A secret that starts with `enc:v1:` is now stored encrypted and read back correctly.
- The OAuth callback no longer crashes on a stray `%` followed by a non-ASCII character.

## [2026.11.23] - 2026-11-23

### Changed
- The request title field now uses the same corner radius as the URL bar with the method button.

## [2026.11.22] - 2026-11-23

### Changed
- The search bar (Ctrl+F) is larger and its close button and checkboxes (match case, regexp, by word) are vertically centered.

## [2026.11.21] - 2026-11-20

### Changed
- The request tabs now sit below the title bar (environment, proxy and window buttons) instead of in it.

## [2026.11.20] - 2026-11-20

### Fixed
- Ctrl+F now always searches the response body (it used to open the Windows find bar unless the response had focus). The search bar appears inside the response and uses the app colors.

## [2026.11.19] - 2026-11-19

### Changed
- Proxy settings moved from the top bar into Settings (proxy URL plus an on/off checkbox). The top bar now only shows "Proxy on / Proxy off"; clicking it toggles the proxy (the URL is kept).

## [2026.11.18] - 2026-11-19

### Added
- Select several requests/folders in the sidebar with Ctrl+click and drag them to a new place together (order is kept).
- Ctrl+F in the response opens a search in the body (next/previous match, case, regex). Also available in the script and body editors.
- The request title is shown above the address bar and can be edited there (renames the request).

## [2026.11.17] - 2026-11-18

### Added
- `npm run build:x64` and `npm run build:arm64` build a single architecture.

### Changed
- Build output: the installer and the portable exe are now placed directly in `target\release-x64` / `target\release-aarch64`. The portable exe is versioned, e.g. `PulseRequest_2026.11.17_x64.exe`.

## [2026.11.16] - 2026-11-18

### Changed
- The selected request tab and script sub-tab (e.g. Scripts › After response) are now remembered per request instead of being shared by all requests.

## [2026.11.15] - 2026-11-18

### Added
- Encrypted export: "Export: encrypted with password" in the share menu and the collection context menu writes a `.pulse.json` that keeps tokens, passwords, API keys and secret variables, encrypted with a password you choose. Importing such a file asks for the password.

### Changed
- Normal `.pulse.json` exports (without password) now also remove credentials stored in the collection (tokens, passwords, API keys, client secrets), not just secret environment variables.

## [2026.11.14] - 2026-11-17

### Fixed
- The Settings dialog is wider, so the credential protection row (label, status and button) fits on one line.

## [2026.11.13] - 2026-11-17

### Changed
- Credentials (tokens, passwords, API keys, secret variables) are now protected automatically: on first start PulseRequest creates a random key and keeps it in the Windows Credential Manager, bound to your Windows account. No password prompt on startup any more; the data stays encrypted and cannot be read on another PC or under another user.
- Existing workspaces without protection are encrypted automatically on the next start. Workspaces with a master password keep asking for it; in Settings you can switch to the Windows key (no password needed, you are already unlocked) or back to a master password, and the data is re-encrypted.
- When an update is available, a "Update <version>" button now appears in the title bar, left of the environment selector; it opens the info dialog where you can install it.
- The update controls in the info dialog no longer wrap awkwardly in narrow windows.

## [2026.11.12] - 2026-11-17

### Added
- Automatic updates: PulseRequest checks GitHub for a newer release shortly after start (a dot appears on the info button) and can install it in place. In the info dialog (next to Settings) you can also check manually and click "Install update and restart".

## [2026.11.11] - 2026-11-17

### Added
- Right-click menu on collections and folders now has "New folder", which creates a subfolder directly inside it.

### Changed
- The selected request sub-tab (e.g. Scripts, including Before request / After response) now stays selected when you switch to another request and back, which makes comparing easier.

### Fixed
- Closing request tabs with the middle mouse button no longer fails when the tab bar's scrollbar is visible.

## [2026.11.10] - 2026-11-13

### Added
- Postman import now understands OAuth 2.0 authorization (grant type, token and authorization URL, client ID/secret, scope, username/password, redirect URI) instead of treating it as "inherit".

### Fixed
- OpenAPI export now uses the authorization of the nearest folder for requests that inherit it, not only the collection's.

## [2026.11.9] - 2026-11-13

### Added
- Each release now also includes a portable version (ZIP with the plain `.exe`, no installer) for Windows x64 and ARM64.

## [2026.11.8] - 2026-11-13

### Changed
- Releases are now built automatically: pushing a version tag publishes the Windows installers (x64 and ARM64) on GitHub, using the matching section of this changelog as the release notes.

## [2026.11.7] - 2026-11-13

### Added
- Password protection: on first start PulseRequest asks you to set a password (you can postpone it and set it later under Settings). Credentials stored in your workspace files (Bearer tokens, passwords, API keys, OAuth client secrets and secret environment variables) are then saved encrypted (Argon2id + ChaCha20-Poly1305) and the app asks for the password at startup. Existing plain-text credentials are encrypted when you set the password. There is no password recovery: if you forget it, the encrypted values are lost. Plain-text variables, URLs and scripts stay readable; mark a variable as Secret to encrypt it. Exports (.pulse.json) are not encrypted.

## [2026.11.6] - 2026-11-13

### Changed
- The app identifier is now `de.kurim.pulserequest` (was `dev.pulserequest.desktop`). On first start your workspace and saved settings are copied over from the old folder automatically; the old folder is left untouched and can be deleted later.

## [2026.11.5] - 2026-11-12

### Changed
- A new workspace now starts empty instead of with the httpbin sample collection; the sidebar shows a hint on how to create or import requests. Existing workspaces keep their data.

## [2026.11.4] - 2026-11-12

### Fixed
- ARM64 build failed because the script engine (rquickjs) ships no bindings for Windows ARM64; they are now generated during the ARM64 build (needs LLVM, see README).

## [2026.11.3] - 2026-11-12

### Fixed
- ARM64 build (`npm run build:all`) failed with "failed to find tool clang": the script now looks for clang (PATH, Visual Studio, LLVM install) and explains how to install it if missing.

## [2026.11.2] - 2026-11-12

### Added
- `npm run build:all` builds the x64 and ARM64 installers in one run, into `target\release-x64` and `target\release-aarch64`.

## [2026.11.1] - 2026-11-12

### Added
- Native Windows on ARM64 (Snapdragon) support: the CI now builds an ARM64 installer (`aarch64-pc-windows-msvc`).

## [2026.11.0] - 2026-11-12

### Added
- This changelog, shown in the app via the info button next to Settings in the sidebar.

### Changed
- Versioning switched from `0.x.y` to calendar versioning `YEAR.MONTH.PATCH`.

## [0.2.1] - 2026-11-12

### Changed
- Deleting requests, collections and folders in the sidebar now asks for confirmation.

## [0.2.0] - 2026-11-11

### Added
- Settings dialog with UI language (German/English) and restoring open tabs on startup.
- Splash screen in its own small borderless window; the main window shows once loaded.
- Hover over `{{variable}}` shows the resolved value and its source (also in auth fields, value is editable); `{{variable}}` in script source is replaced before running.
- Script editor: auto-closing brackets and quotes, `pm.`/`pr.` autocompletion, hover docs for the script API.
- Duplicate requests/folders via context menu and Ctrl+D.
- The main window remembers position, size and maximized state.
- Import `.json`/`.yaml` files by dropping them on the window.
- Environment export moved into the environment editor.

### Changed
- UI redesigned after Felix's mockup (logo header, top bar with tabs, environment/proxy/window controls, card tables, modal, empty state); themed select popup.
- New app icon in the purple palette; bundle identifier is now `dev.pulserequest.desktop` (existing workspace is migrated).
- `pm.request.url.query` includes disabled params and is writable; migration writes `pr`.
- CodeMirror split into its own chunk.

### Fixed
- The bound environment is re-applied on tab switches only.

## [0.1.0] - 2026-11-09

First working version, built in five phases.

### Added
- Core: HTTP client, collections and environments stored on disk, variable substitution, proxy support, cookie jar, per-request timeout.
- Script engine (QuickJS) with the `pm.*` API, `pm.test`/`pm.expect`, `pm.crypto` (including RSA-SHA256 signing), `pm.globals`, `pm.collectionVariables`, `pm.request.headers.upsert`, legacy Postman sandbox API and a `pr` alias for `pm`; migration button for legacy scripts.
- Desktop app (Tauri v2, SolidJS, TailwindCSS, CodeMirror 6) with request tabs, custom title bar, purple theme, Docs tab per request and a console showing every sent request.
- Import and export: OpenAPI 3.0/3.1, Postman v2.1 (including auth, scripts, variables, descriptions), `.pulse.json` bundles; native save/open dialogs.
- Collection and folder overview with auth, scripts, variables and runs, inherited by children.
- Auth: OAuth 2.0 (client credentials, password, authorization code with PKCE and refresh).
- Environments: default environment per collection/folder, `file` and `secret` variables (OS keychain), native file picker.
- Collection runner with iterations, CSV/JSON data files and test results.
- Scripts tab with Before request / After response, Tests tab in the response.
- Sidebar: drag & drop to sort and move, resizable panels, persisted order and folder state.
- Form-data file fields in the Body tab.
