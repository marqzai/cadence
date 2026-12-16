# PRODUCT.md — Cadence

## What is Cadence

**Cadence** is a 100% local, privacy-first desktop and headless studio for **kinetic captions and animated dynamic titles**, built in Rust. It turns audio or scripts into post-production-grade animated captions (true-alpha ProRes 4444, PNG sequences, FCPXML 1.10 bundles, or continuous overlay video) and integrates directly with video editor timelines and AI agent automation workflows.

## Value Proposition

- **100% local and private**: word-level transcription (`faster-whisper`), AI creative direction (`llama.cpp` + GGUF), and deterministic rendering (`tiny-skia`) run entirely on the user's machine — no mandatory subscription, no cloud queue, and no sending audio or scripts to third parties.
- **Single deterministic engine**: everything shown in a gallery card, the live preview, and the final rendered file flows through the exact same pure pipeline `render_frame_with_words`.
- **Granular 3-level control**: edit at the **Global** level, override a specific **Cue**, or highlight an individual **Word** (font, color/gradient, scale, weight, curve, emphasis, offset, rotation) without losing customizations when adjusting higher levels.
- **Built for humans and agents (GUI + CLI + MCP)**: the same `.ccproj` project file can be created and refined in the desktop UI, scripted via `cadence-cli --json`, or driven by AI agents through `cadence-mcp` (14 JSON-RPC 2.0 tools over `stdio`).

## Target Audience

1. **Video editors and content creators** (YouTube, Reels, Shorts, TikTok, courses, and podcasts) using **FilmCraft**, **EffectCraft**, **DaVinci Resolve** (Free/Studio), and other NLEs.
2. **Post-production and automation teams** that need batch-generated animated captions or captioning integrated into media pipelines.
3. **AI-agent-assisted workflows** that transcribe audio, apply 3-level typographic direction, visually inspect PNG frames, and publish straight to the timeline automatically.

## Core Product Workflows

1. **Transcription or import**: import `.srt`, type captions manually, or transcribe local audio / timeline audio tracks directly (`faster-whisper`, with Light / Balanced / Accurate profiles and CUDA → CPU fallback).
2. **Template selection & creative direction**: choose from **41 animated templates**, apply saved presets, or use **Local Creative Direction** (`Qwen2.5 1.5B/3B/7B` via `llama.cpp` or instant heuristic mode).
3. **3-level refinement + Live preview**: fine-tune style and rhythm (18 Bézier curves, curve editor, `ByCue` / `ByWord` granularity) while watching the looping `Cue` or full `Sequence`, with full undo/redo (`Ctrl+Z` / `Ctrl+Shift+Z`).
4. **Rendering and delivery**:
   - **Direct timeline insertion**: FilmCraft (`9886`), EffectCraft (`9877`), and DaVinci Resolve Studio (Scripting API), with per-cue clip tracking for clean re-editing and replacement.
   - **Universal export**: **FCPXML 1.10** + ProRes 4444 bundle (DaVinci Resolve Free/Studio, Final Cut, Premiere), **PNG RGBA sequences**, or **continuous overlay video** (`alpha`, chroma `green`, `black` background).

## Scope and Boundaries

### Included in v1
- Linux desktop app (Flatpak, `.deb`, `.rpm`, `.AppImage`), headless CLI (`cadence-cli`), and MCP server (`cadence-mcp`).
- 41 deterministic templates, 7 bundled OFL font families + system fonts, Unicode support (LTR scripts).
- Native integration with FilmCraft, EffectCraft, and DaVinci Resolve (live Studio + FCPXML 1.10).

### Out of scope for v1
- RTL scripts (Arabic, Hebrew).
- Cloud rendering, mandatory accounts, or telemetry.
- Direct editing inside external editor repositories or Flatpaks (Cadence always operates as an external panel or via protocol/export).

## Roadmap and Evolution

For the detailed plan covering additional platforms (Windows/macOS), Premiere Pro (UXP/CEP), CapCut/Edits, and distribution strategy, see [docs/ROADMAP.md](docs/ROADMAP.md).
