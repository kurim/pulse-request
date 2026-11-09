# PulseRequest

Nativer, lokaler API-Client in Rust (Postman-Alternative). Konzept: Phasen 1–4, siehe Roadmap.

## Stand: Phase 1 – Core Engine

`crates/pulse-core` (UI-unabhängig, später von der Tauri-Shell genutzt):

- `model`: Request, Response, Collection, Environment, Body-Typen, Methoden
- `vars`: `{{variable}}`-Ersetzung
- `http`: Ausführung via `reqwest`/`tokio`
- `storage`: JSON-Dateien, Git-freundliches Ordnerlayout

`cargo test` führt alle Tests aus.
