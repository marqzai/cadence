# Repository Instructions — Cadence

See `AGENTS.md` (single source of truth), `README.md`, and `docs/ARCHITECTURE.md` for full project context.

## Architecture Summary
- **Rust workspace** (`edition = "2021"`):
  - `crates/captions-core`: deterministic `tiny-skia` engine, 41 templates (`src/templates/<id>.rs`), layout, 3-level `Style` (Global/Cue/Word), 18 Bézier curves (`MotionCurve`), SRT, `.ccproj`, `patch.rs`, FCPXML 1.10 (`fcpxml.rs`), and ProRes 4444 / overlay / PNG / GIF encoding. No UI or network dependencies.
  - `crates/captions-client`: `EditorAdapter`, standalone TCP JSON-line client for FilmCraft (`9886`) and EffectCraft (`9877`), and `ResolveStudioAdapter` for DaVinci Resolve Studio.
  - `crates/captions-app`: desktop GUI `cadence` (`egui`/`eframe 0.38`), CLI `cadence-cli`, and JSON-RPC 2.0 MCP server `cadence-mcp` (14 tools over `stdio`).

## Rules and Conventions
- **Determinism**: animations are pure functions of `t` (`render_frame_with_words`), with no hidden state; randomness uses a fixed `seed`.
- **Templates**: one module per template exposing `DEF: TemplateDef`.
- **Parity**: `.ccproj` editing features must stay consistent across the GUI, `cadence-cli`, and `cadence-mcp`.
- **Language**: code, identifiers, comments, documentation, and internal files are in English; the desktop app UI supports English and Portuguese.
- **Scope**: never modify repositories or Flatpaks of external editors.

## Validation
- Run `cargo test --workspace` (and `cargo check --workspace`) before finishing changes.
