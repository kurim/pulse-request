# PulseRequest

Nativer, lokaler API-Client (Postman-Alternative): Tauri v2 + Rust-Core, UI mit SolidJS, TailwindCSS und CodeMirror 6.

## Aufbau

- `crates/pulse-core`: Datenmodell, `{{variablen}}`, HTTP (`reqwest`), JSON-Storage (Git-freundlich)
- `crates/pulse-script`: Pre-request / After-response Skripte (QuickJS, `pm.*`, `pm.crypto`)
- `src-tauri`: Tauri-Shell. IPC-Commands: `load_workspace`, `save_collection`, `save_environments`, `send_request` (Pre-Skript → HTTP → After-Skript), `cancel_request`
- `src`: Frontend (SolidJS)

## Entwickeln / starten

Voraussetzungen: Rust (stable), Node 20+, unter Windows WebView2 (in Win 11 vorinstalliert).

```bash
npm install
npm run tauri dev     # App mit Hot-Reload starten
npm run tauri build   # Installer (NSIS) bauen -> src-tauri/target/release/bundle
npm run tauri build -- --target aarch64-pc-windows-msvc   # Windows ARM64 (Snapdragon); vorher: rustup target add aarch64-pc-windows-msvc + VS "ARM64 build tools" + clang (`winget install LLVM.LLVM`)
npm run build:x64     # nur x64 -> target\release-x64 (PulseRequest_<Version>_x64.exe portabel + Installer *-setup.exe)
npm run build:arm64   # nur ARM64 -> target\release-aarch64
npm run build:all     # (braucht clang, wird automatisch gesucht) x64 + ARM64 in einem Lauf -> target\release-x64, target\release-aarch64
```

Daten liegen im App-Datenordner (`…/de.kurim.pulserequest/workspace`). Mit der Umgebungsvariable `PULSE_WORKSPACE=<Ordner>` kann die App auf einen Git-Checkout einer Collection zeigen.

`cargo test --workspace` führt die Rust-Tests aus, `scripts/build.sh` alle Checks plus Build.
