# AGENTS.md — Cadence

Read [README.md](README.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) first: they summarize the design decisions and current architecture. Do not reopen closed decisions without asking the user.

## Workspace Overview

Rust workspace (`edition = "2021"`, license `AGPL-3.0-or-later`) with **3 crates** and **3 binaries**:

| Crate | Responsibility |
|---|---|
| `crates/captions-core` | Deterministic render engine (`tiny-skia`), fonts (system + bundled OFL), text layout, 3-level `Style` (Global / Cue / Word), `MotionCurve` (18 Bézier presets) + `AnimGranularity` (`ByCue` / `ByWord`), **41 templates** (`src/templates/<id>.rs`), SRT parser/writer, `.ccproj` projects, partial JSON patches (`patch.rs`), **FCPXML 1.10** exporter (`fcpxml.rs`), presets, `Config`, and ProRes 4444 / continuous overlay / PNG / GIF encoding. Zero UI or network dependencies. |
| `crates/captions-client` | `EditorAdapter` trait, standalone TCP JSON-line Control Protocol client for **FilmCraft** (port `9886`) and **EffectCraft** (port `9877`), and live `ResolveStudioAdapter` connector for **DaVinci Resolve Studio** (`resolve.rs`). |
| `crates/captions-app` | Binaries `cadence` (`egui`/`eframe 0.38` GUI, frameless window, `History<T>` undo stack, local `faster-whisper` transcription, local `llama.cpp`/GGUF Creative Direction), `cadence-cli` (headless CLI with `--json`), and `cadence-mcp` (JSON-RPC 2.0 MCP server over `stdio` with 14 tools). |

## Fixed Decisions

- **Language and UI**: Rust (workspace). Desktop UI in `egui`/`eframe`, **external** panel alongside the editors.
- **Single deterministic engine**: gallery cards (GIFs in `assets/previews/`), live preview (`Cue` and `Sequence`), and final export all use the exact same pipeline `render_frame_with_words(template, text, style, words, w, h, t, dur)`. Animations are pure functions of time `t`, with no hidden state (randomness always comes from a fixed-`seed` hash).
- **3-level customization**: Global, Cue, and Word. Higher-level edits use `Style::propagate_diff` to preserve specific overrides on individual cues and words.
- **Editors and protocols**:
  - **FilmCraft** and **EffectCraft** have equal priority and have no plugin API (they are Flatpaks). Integration happens strictly via the Control Protocol (TCP JSON-line with `auth` handshake + legacy per-frame fallback) and CLIs (`filmcraft-cli`, `effectcraft-cli`). Standalone client; do not depend on the Craft Companion crate.
  - **DaVinci Resolve**: live integration for Studio (`ResolveStudioAdapter`) and universal **FCPXML 1.10** export for Free/Studio.
- **Render outputs**: ProRes 4444 `.mov` with true alpha (one clip per cue on a regular video track), PNG RGBA sequences, FCPXML 1.10 bundles, and continuous overlay video (`alpha`, chroma `green`, `black` background).
- **GUI / CLI / MCP parity**: project operations must work consistently on `.ccproj` files via `captions-core::patch`, `cadence-cli` (`--json`), and `cadence-mcp`.
- **Fonts and text**: all system fonts (searchable) + bundled OFL font pack (`assets/fonts/`). 1–3 lines per cue, automatic line wrapping by max width, configurable line count and words per line. Unicode supported; RTL out of scope for v1.
- **Edit boundary**: never modify external editor repositories or Flatpaks.

## Code Conventions

- **Templates**: one template = one module in `crates/captions-core/src/templates/<id>.rs` exposing `DEF: TemplateDef` with typed parameters, defaults, and metadata. When adding or modifying templates, update the registry in `templates/mod.rs`, regenerate previews (`cadence-cli previews` or `cargo run --release -p captions-core --example previews`), and update tests.
- **Language**: all code, identifiers, technical comments, documentation, JSON keys, and internal repository files are in **English**. The desktop application UI supports **English** and **Portuguese** (via i18n).
- **Quality**: run `cargo test --workspace` before finishing any code change. Avoid adding unnecessary dependencies to `captions-core` (keep it free of UI and network dependencies).

## Essential Commands

```bash
# Verification and tests
cargo check --workspace
cargo test --workspace
docker compose run --rm test

# Run the binaries
cargo run --release --bin cadence          # Desktop GUI
cargo run --release --bin cadence-cli -- templates --json
cargo run --release --bin cadence-mcp      # JSON-RPC 2.0 MCP server over stdio

# Regenerate preview GIFs for all 41 templates
cargo run --release -p captions-core --example previews

# Packaging (outputs to dist/)
sh packaging/build-all.sh                  # Flatpak, .deb, .rpm, and .AppImage
```

## MCP Server (`cadence-mcp`)

The repository exposes `.mcp.json` with the `cadence` server (`cargo run --quiet --bin cadence-mcp`), providing 14 JSON-RPC 2.0 tools:
- Discovery: `cadence_list_templates`, `cadence_list_curves`, `cadence_list_fonts`
- Transcription: `cadence_transcribe_audio`
- `.ccproj` Project: `cadence_project_create`, `cadence_project_inspect`, `cadence_project_update_global`, `cadence_project_update_cue`, `cadence_project_update_words`, `cadence_project_regroup_cues`
- Render & Editors: `cadence_render_preview_frame`, `cadence_render_export`, `cadence_editor_list_tracks`, `cadence_editor_push`

## Reference Documentation

- [README.md](README.md) — overview, features, CLI, and packaging.
- [PRODUCT.md](PRODUCT.md) — product vision, core workflows, and scope boundaries.
- [DESIGN.md](DESIGN.md) — design system, tokens (`theme.rs`), typography, and motion.
- [ATTRIBUTION.md](ATTRIBUTION.md) — license (`AGPL-3.0-or-later`), OFL fonts, and third-party credits.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — crate architecture, pipeline, and local storage.
- [docs/TEMPLATES.md](docs/TEMPLATES.md) — template catalog and typographic conventions.
- [docs/PROTOCOL.md](docs/PROTOCOL.md) — FilmCraft and EffectCraft Control Protocol.
- [docs/UI.md](docs/UI.md) — interface layout, interactions, and shortcuts.
- [docs/TESTING.md](docs/TESTING.md) — test coverage and strategy.
- [docs/ROADMAP.md](docs/ROADMAP.md) — product and integration roadmap.

## Skills

The public [`cadence` skill](skills/cadence/SKILL.md) guides agents using the product through MCP or CLI. See the [README](README.md#for-ai-agents) for installation.

Local development skills in `.agents/skills` are symlinks from `~/.agents/skills-library`.

- **Animation**: `animate`, `animation-vocabulary`, `choreograph`, `animation-performance`, `emil-design-eng` (easing, timing, template choreography).
- **Video/media**: `video`, `media-use`, `style-sampling`.
- **Design/UI**: `design`, `canvas-design`, `brand`.
- **Engineering**: `domain-modeling`, `improve-codebase-architecture`, `implement`, `grilling`, `setup-pre-commit`.

## Useful Editor Inspection

Before assuming command names or signatures for editor import/timeline actions, query them directly:

```bash
flatpak run --command=filmcraft-cli ai.storyteller.filmcraft commands --json
flatpak run --command=effectcraft-cli ai.storyteller.effectcraft commands --json
```
