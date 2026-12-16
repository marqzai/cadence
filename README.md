<p align="center">
  <img alt="Cadence" src="assets/icons/cadence-256.png" width="128">
</p>

<h1 align="center">Cadence</h1>

<p align="center">
  <a href="https://github.com/marqzdt/cadence/stargazers"><img src="https://img.shields.io/github/stars/marqzdt/cadence?style=flat" alt="GitHub stars"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--or--later-blue.svg" alt="License AGPL-3.0-or-later"></a>
  <img src="https://img.shields.io/badge/rust-edition%202021-orange.svg" alt="Rust 2021">
  <a href="docs/TEMPLATES.md"><img src="https://img.shields.io/badge/templates-41%20animated-8A2BE2.svg" alt="41 Animated Templates"></a>
  <a href="#mcp-server-cadence-mcp"><img src="https://img.shields.io/badge/MCP-14%20tools-2ea44f.svg" alt="MCP 14 tools"></a>
  <img src="https://img.shields.io/badge/runtime-100%25%20local-111827.svg" alt="100% local">
  <a href="#packaging-and-docker"><img src="https://img.shields.io/badge/Linux-Flatpak%20%7C%20.deb%20%7C%20.rpm%20%7C%20AppImage-555555.svg" alt="Linux packages"></a>
</p>

<p align="center"><b>The open-source kinetic caption and dynamic title studio — 100% local.</b></p>

<p align="center">Transcribe. Style across 3 levels. Render with true alpha. Built for editors and agents.</p>

<p align="center">
  <a href="#quick-start">Quick Start</a> ·
  <a href="#41-templates-in-action">Templates</a> ·
  <a href="#how-it-works">How It Works</a> ·
  <a href="#for-ai-agents">MCP &amp; Agents</a> ·
  <a href="#packaging-and-docker">Packaging</a> ·
  <a href="#documentation">Docs</a> ·
  <a href="#community">Community</a> ·
  <a href="#star-history">Star History</a>
</p>

**Cadence** is a desktop and headless studio built in Rust that turns audio or scripts into post-production-grade kinetic captions and animated titles. Transcribe with word-level timestamps, pick from **41 deterministic templates**, refine at the **Global, Cue, or Word** level, and deliver straight to the timeline of **FilmCraft**, **EffectCraft**, or **DaVinci Resolve** (live Studio integration or universal **FCPXML 1.10**) — no cloud, no subscription, and no uploading your audio to third parties.

Under the hood, a single deterministic engine (`tiny-skia`) powers the gallery cards, live preview, and final exports in **ProRes 4444** with true alpha, PNG RGBA sequences, FCPXML 1.10 bundles, or continuous overlay video. Drive it from the desktop app, automate it in scripts with `cadence-cli --json`, or let your AI agent run the full pipeline via `cadence-mcp`.

## Quick start

### Desktop app

```bash
cargo run --release --bin cadence
```

In the app, click the editor status chip in the top bar to **Launch editor** (starts the Flatpak with `--control <port>` and an automatic token) and **Connect**. Requires `ffmpeg` on `PATH` (or `CADENCE_FFMPEG`; already bundled in the Flatpak). Without FFmpeg, you can still export **PNG RGBA sequences**.

The desktop interface supports English and Portuguese. It chooses an initial language from the system locale; change it at any time in **Preferences → General → Language**.

### Via CLI (`cadence-cli`)

Build the binaries from a checkout with `cargo build --release --bins`, then add `target/release` to your `PATH` (or invoke each binary from that directory).

```bash
# Structured JSON resource discovery
cadence-cli templates --json
cadence-cli curves --json
cadence-cli fonts --bundled-only --json

# Create and style a .ccproj project across 3 levels (Global / Cue / Word)
cadence-cli project new demo.ccproj --template karaoke_pop --srt captions.srt --json
cadence-cli project set-global demo.ccproj --patch '{"size":124,"fill":"#FFD700","curve":"Overshoot"}' --json
cadence-cli project set-word demo.ccproj --cue 1 --word 1 --patch '{"emphasis":true,"color":"#00FFAA"}' --json
cadence-cli project regroup demo.ccproj --ranges '[[0,2],[2,4]]' --json

# Render a preview frame, FCPXML 1.10 bundle, or continuous overlay video
cadence-cli render frame demo.ccproj --t 0.5 --out preview.png --w 1920 --h 1080
cadence-cli render fcpxml demo.ccproj ./resolve_bundle --w 1920 --h 1080 --fps 30
cadence-cli render overlay demo.ccproj overlay.mp4 --bg green --w 1920 --h 1080 --fps 30

# Push directly to the timeline (DaVinci Resolve Studio, FilmCraft, EffectCraft)
cadence-cli editor status --editor resolve --json
cadence-cli editor tracks --editor resolve --json
cadence-cli editor push demo.ccproj --editor resolve --track auto
cadence-cli editor push demo.ccproj --editor film --port 9886 --token <64 hex> --track new
```

### For AI agents

Install the [`cadence` skill](skills/cadence/SKILL.md) in your agent's workspace. It guides the agent through transcription, caption styling, preview, and delivery.

```bash
npx skills add marqzdt/cadence --skill cadence
```

To try the skill from a local checkout, run `npx skills add /path/to/cadence --skill cadence` from the workspace where you want to use it.

The skill uses the local `cadence-mcp` server or falls back to `cadence-cli` on `PATH`. Enable the server in your agent's MCP settings to use the native tools. The repository ships with [`.mcp.json`](.mcp.json) for clients that read that format.

```json
{
  "mcpServers": {
    "cadence": {
      "command": "cargo",
      "args": ["run", "--quiet", "--bin", "cadence-mcp"]
    }
  }
}
```

The configuration above runs Cargo from the Cadence checkout. For another workspace, set the server's working directory to the checkout or point the server command at an installed `cadence-mcp` binary with no arguments.

Try asking your agent to _"Use the Cadence skill to transcribe `interview.wav`, style it with the `editorial_serif_mix` template, highlight the numbers in gold, and show me a PNG preview before exporting a 1080p 30 fps FCPXML bundle."_

<details>
<summary>Requirements, GPU acceleration, and optional local AI features</summary>

- **Video rendering**: requires `ffmpeg` (or the `CADENCE_FFMPEG` environment variable). The Flatpak bundles FFmpeg automatically.
- **Local transcription (`faster-whisper`)**: **Light**, **Balanced**, and **Accurate** profiles, with automatic CUDA acceleration and seamless CPU fallback. Accepts local media files or audio tracks extracted straight from the timeline.
- **Local AI Creative Direction (`llama.cpp` + GGUF)**: optional and downloaded on demand in 3 profiles (`Light — Qwen2.5 1.5B`, `Balanced — Qwen2.5 3B`, `Accurate — Qwen2.5 7B`) with automatic RAM/Vulkan GPU detection + CPU fallback, plus an instant zero-download heuristic mode.
- **Local storage**: settings and presets live in `~/.config/cadence/`; renders, transcripts, and AI models live in `~/.local/share/cadence/`.

</details>

## Four ways to use it

| | Best for | How to start |
| --- | --- | --- |
| **Desktop App (`cadence`)** | Video editors and creators on Linux. Translucent UI (`egui`), 41 looping previews, `Cue`/`Sequence` live preview, local transcription, and AI Creative Direction. | `cargo run --release --bin cadence` or install via [Flatpak / `.deb` / `.rpm` / `AppImage`](#packaging-and-docker) |
| **Live Editor Timelines** | Dropping and re-editing captions directly on the video track of **FilmCraft** (`9886`), **EffectCraft** (`9877`), and **DaVinci Resolve Studio** (or **FCPXML 1.10** on Resolve Free). | Click **Connect** in the top bar or run `cadence-cli editor push` |
| **Headless CLI (`cadence-cli`)** | Batch automation, media pipelines, and reproducible scripts operating on `.ccproj` projects with structured `--json` output. | `cargo run --release --bin cadence-cli -- templates --json` |
| **AI Agents (`cadence-mcp`)** | Claude Code, Cursor, Codex, Antigravity, and any MCP client running the complete workflow via 14 JSON-RPC 2.0 tools over `stdio`. | Point your agent to [`.mcp.json`](.mcp.json) in the repository root |

## 41 templates in action

Every template runs on the same deterministic engine and supports **Global**, **Cue**, and **Word** overrides, **18 Bézier curve presets** (plus an interactive curve editor), and **`ByCue` | `ByWord`** animation granularity.

<table>
  <tr>
    <td align="center" valign="bottom"><img src="assets/previews/karaoke_pop.gif" width="195" alt="Karaoke Pop"><br><b>Karaoke Pop</b></td>
    <td align="center" valign="bottom"><img src="assets/previews/viral_mix.gif" width="195" alt="Viral Kinetic Mix"><br><b>Viral Kinetic Mix</b></td>
    <td align="center" valign="bottom"><img src="assets/previews/editorial_serif_mix.gif" width="195" alt="Editorial Serif Mix"><br><b>Editorial Serif Mix</b></td>
    <td align="center" valign="bottom"><img src="assets/previews/selection_box.gif" width="195" alt="Selection Box"><br><b>Selection Box</b></td>
  </tr>
  <tr>
    <td align="center" valign="bottom"><img src="assets/previews/torn_paper.gif" width="195" alt="Torn Paper"><br><b>Torn Paper</b></td>
    <td align="center" valign="bottom"><img src="assets/previews/spotlight_sweep.gif" width="195" alt="Spotlight Sweep"><br><b>Spotlight Sweep</b></td>
    <td align="center" valign="bottom"><img src="assets/previews/stacked_echo.gif" width="195" alt="Stacked Echo"><br><b>Stacked Echo</b></td>
    <td align="center" valign="bottom"><img src="assets/previews/duo_invert.gif" width="195" alt="Duo Invert"><br><b>Duo Invert</b></td>
  </tr>
  <tr>
    <td align="center" valign="bottom"><img src="assets/previews/corner_crosshair.gif" width="195" alt="Corner Crosshair"><br><b>Corner Crosshair</b></td>
    <td align="center" valign="bottom"><img src="assets/previews/numbered_badge.gif" width="195" alt="Numbered Badge"><br><b>Numbered Badge</b></td>
    <td align="center" valign="bottom"><img src="assets/previews/curved_arc.gif" width="195" alt="Curved Arc"><br><b>Curved Arc</b></td>
    <td align="center" valign="bottom"><img src="assets/previews/saas_rack_focus.gif" width="195" alt="SaaS Rack Focus"><br><b>SaaS Rack Focus</b></td>
  </tr>
</table>

Browse all **41 templates** and their typed parameters in [docs/TEMPLATES.md](docs/TEMPLATES.md) or via `cadence-cli templates --json`.

## What you can create

| Workflow | How |
| --- | --- |
| **Reels, TikToks, and Shorts** with word-synced viral captions | Transcribe local audio (`faster-whisper`), apply `karaoke_pop` or `viral_mix`, and highlight key words |
| **YouTube, courses, and podcasts** transcribed straight from the timeline | Extract the audio track from **FilmCraft** or **EffectCraft**, review cues, and push with one click |
| **Editorial titles, chapters, and lower-thirds** | Mix typography (`editorial_serif_mix`, `torn_paper`, `numbered_badge`, `saas_rack_focus`) with 7 bundled OFL families + system fonts |
| **Non-destructive timeline re-editing** | `.ccproj` tracks each clip per cue and per editor — tweak the style and replace clips at the exact same timecode |
| **Universal delivery to DaVinci Resolve, Final Cut, and Premiere** | Export **FCPXML 1.10** bundles + **ProRes 4444** clips with true alpha (`cadence-cli render fcpxml`) |
| **Overlays for CapCut, Edits, and quick composites** | Render continuous overlay video (`alpha`, chroma `green`, or `black` background) or **PNG RGBA** sequences |
| **Local AI or agent-driven creative direction** | Use the local `llama.cpp` director (Qwen2.5 1.5B / 3B / 7B GGUF) or delegate the entire project through `cadence-mcp` |

## MCP Server (`cadence-mcp`)

The `cadence-mcp` server speaks JSON-RPC 2.0 over `stdio` and exposes **14 tools** with full parity over `.ccproj` projects:

| Category | Tools | What it does |
| --- | --- | --- |
| **Discovery** | `cadence_list_templates`, `cadence_list_curves`, `cadence_list_fonts` | Lists all 41 templates (with schemas), 18 Bézier curves, and system/OFL fonts |
| **Transcription** | `cadence_transcribe_audio` | Transcribes local audio with word-level timestamps via `faster-whisper` |
| **`.ccproj` Project** | `cadence_project_create`, `cadence_project_inspect`, `cadence_project_update_global`, `cadence_project_update_cue`, `cadence_project_update_words`, `cadence_project_regroup_cues` | Creates, inspects, applies 3-level patches (Global / Cue / Word), and regroups cues |
| **Render & Editors** | `cadence_render_preview_frame`, `cadence_render_export`, `cadence_editor_list_tracks`, `cadence_editor_push` | Renders PNG frames for visual inspection, exports (ProRes/PNG/FCPXML/overlay), and pushes to the timeline |

## How it works

In Cadence, every frame is a **pure function of time `t`**:

```text
render_frame_with_words(template, text, style, words, w, h, t, dur) ──► RGBA frame
```

- **No hidden state**: randomness always derives from a fixed-`seed` hash — the same `.ccproj` produces byte-identical frames across the gallery, live preview, and final export.
- **Clean 3-level inheritance**: changes at the **Global** or **Cue** level use `Style::propagate_diff`, propagating only the modified fields while preserving specific overrides on individual cues and words.
- **Declarative partial patches**: the GUI, CLI, and MCP server all apply the exact same JSON patch format:

```json
{
  "size": 124,
  "fill": "#FFD700",
  "curve": "Overshoot",
  "anim_granularity": "ByWord"
}
```

## Why Cadence?

- **100% local and private**: transcription (`faster-whisper`), creative AI (`llama.cpp`/GGUF), and rasterization (`tiny-skia`) all run on your machine — no accounts, no telemetry, and zero per-render costs.
- **Single deterministic engine**: what you see in the gallery card and live preview (`Cue` or `Sequence`) is pixel-identical to the clip dropped on your timeline.
- **3-level customization**: full control over typography, color/gradient, outline, shadow, free X/Y positioning, Bézier curves, and per-cue or per-word granularity — backed by full `Ctrl+Z` / `Ctrl+Shift+Z` undo/redo history.
- **True alpha and flexible delivery**: ProRes 4444 (`.mov`), PNG RGBA sequences, **FCPXML 1.10** bundles, and continuous overlay video (`alpha`, chroma `green`, `black` background).
- **GUI + CLI + MCP parity**: start a project from an agent or script, open it in the desktop app for fine-tuning — or vice versa — on the same `.ccproj` file.
- **Open source**: `AGPL-3.0-or-later` license, written in Rust, shipping with 7 bundled OFL font families (`Poppins`, `Playfair Display`, `Anton`, `Bebas Neue`, `Oswald`, `Caveat`, `Roboto Mono`).

## Architecture and Crates

| Crate / Directory | Responsibility |
| --- | --- |
| [`crates/captions-core`](crates/captions-core) | Deterministic render engine (`tiny-skia`), fonts (system + OFL), text layout, 3-level `Style`, `MotionCurve` (18 presets), 41 templates, SRT parser, `.ccproj`, JSON patches, **FCPXML 1.10** exporter, and ProRes 4444 / overlay / PNG / GIF encoding. Zero UI or network dependencies. |
| [`crates/captions-client`](crates/captions-client) | `EditorAdapter` trait, standalone Control Protocol TCP JSON-line client for **FilmCraft** (`9886`) and **EffectCraft** (`9877`), and live `ResolveStudioAdapter` connector for **DaVinci Resolve Studio**. |
| [`crates/captions-app`](crates/captions-app) | Binaries `cadence` (`egui`/`eframe` GUI, `History<T>` undo stack, `faster-whisper`, `llama.cpp`/GGUF Creative Direction), `cadence-cli` (headless `--json` CLI), and `cadence-mcp` (JSON-RPC 2.0 MCP server). |
| [`assets/`](assets) | Bundled OFL fonts (`fonts/`), official icons (`icons/`), and the 41 preview GIFs (`previews/`). |
| [`packaging/`](packaging) | Flatpak manifest (`io.github.marqzdt.Cadence`), `.desktop`, AppStream metadata, and Linux build scripts. |

## Packaging and Docker

All packages are built into `dist/` containing the `cadence`, `cadence-cli`, and `cadence-mcp` binaries, icon, `.desktop`, AppStream metadata, and licenses (`AGPL-3.0-or-later` + OFL): The AppImage requires compatible graphics drivers and system libraries, including fontconfig, X11, and a Vulkan loader.

```bash
# Build all formats at once
sh packaging/build-all.sh

# Or individually:
sh packaging/build-flatpak.sh    # Flatpak (requires flatpak-builder + SDK 25.08)
sh packaging/build-deb.sh        # Debian/Ubuntu/Zorin (.deb, requires dpkg-deb)
sh packaging/build-rpm.sh        # Fedora/RHEL/openSUSE (.rpm, requires rpmbuild)
sh packaging/build-appimage.sh   # Portable AppImage (downloads appimagetool automatically if missing)

# Reinstall the Flatpak locally
flatpak install --user --reinstall -y --bundle dist/Cadence-*.flatpak
```

### Reproducible containers (Docker / Compose)

The repository includes [containers/Dockerfile](containers/Dockerfile), [containers/Dockerfile.flatpak](containers/Dockerfile.flatpak), and [compose.yml](compose.yml) with persistent Cargo caching:

```bash
docker compose run --rm test                       # full test suite (includes FFmpeg and fonts)
docker compose run --rm build                      # builds .deb, .rpm, and .AppImage into dist/
docker compose --profile flatpak run --rm flatpak  # builds Flatpak in a container (requires privileged mode)
```

### Local development

```bash
cargo check --workspace
cargo test --workspace
cargo run --release -p captions-core --example previews  # regenerates all 41 preview GIFs
```

## Documentation

- [PRODUCT.md](PRODUCT.md) — product vision, core workflows, and scope boundaries.
- [DESIGN.md](DESIGN.md) — design system, color tokens, typography, geometry, and motion.
- [AGENTS.md](AGENTS.md) — operational guide and conventions for AI agents and contributors.
- [ATTRIBUTION.md](ATTRIBUTION.md) — license, OFL font attribution, and third-party credits.
- [CONTRIBUTING.md](CONTRIBUTING.md) — how to contribute code and new templates.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — crate architecture, render pipeline, and internal modules.
- [docs/ROADMAP.md](docs/ROADMAP.md) — product strategy and technical roadmap (DaVinci Resolve, Premiere Pro, CapCut & Edits).
- [docs/TEMPLATES.md](docs/TEMPLATES.md) — full catalog and conventions for the 41 animated templates.
- [docs/PROTOCOL.md](docs/PROTOCOL.md) — Control Protocol specification for FilmCraft and EffectCraft.
- [docs/UI.md](docs/UI.md) — interface layout, interactions, and keyboard shortcuts.
- [docs/TESTING.md](docs/TESTING.md) — automated testing strategy.

## Community

- [Report a bug or request a feature](https://github.com/marqzdt/cadence/issues).
- [Contribute to Cadence](CONTRIBUTING.md), including code, documentation, and templates.
- [Report a security issue](.github/SECURITY.md).
- Explore the [roadmap](docs/ROADMAP.md) and the [template catalog](docs/TEMPLATES.md).

## Star History

<a href="https://www.star-history.com/#marqzdt/cadence&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=marqzdt/cadence&type=Date&theme=dark">
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=marqzdt/cadence&type=Date">
    <img alt="Star History chart for marqzdt/cadence" src="https://api.star-history.com/svg?repos=marqzdt/cadence&type=Date">
  </picture>
</a>

## License

[AGPL-3.0-or-later](LICENSE) — see [ATTRIBUTION.md](ATTRIBUTION.md) for OFL fonts and third-party dependencies.
