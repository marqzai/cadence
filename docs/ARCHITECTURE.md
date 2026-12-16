# Architecture — Cadence

## Overview

```
┌───────────────────────────────── captions-app (egui) ─────────────────────────────────┐
│ Gallery (41 GIFs) │ Preview (Cue/Sequence) │ Captions & Words │ 3-Level Inspector     │
│ Local Transcription (faster-whisper) │ Local AI Creative Direction (llama.cpp + GGUF) │
└──────────────┬───────────────────────────────────────────────┬────────────────────────┘
               │ render / encode                               │ inspect / import / place
        captions-core                                   captions-client
  (layout, 41 templates, curves,                 (Control Protocol TCP JSON-line +
   tiny-skia raster, SRT, .ccproj,                audio/video track discovery)
   ProRes 4444 / PNG / GIF)                             ──► FilmCraft / EffectCraft
```

Rust workspace with 3 crates:

| Crate | Responsibility |
|---|---|
| `captions-core` | Fonts (system + bundled OFL), text layout, `Style` (Global/Cue/Word, `MotionCurve` with 18 presets, `AnimGranularity` `ByCue`/`ByWord`), 41 animated templates, `tiny-skia` rasterizer, SRT parser, `.ccproj` projects, partial JSON patches (`patch.rs`), FCPXML 1.10 exporter (`fcpxml.rs`), presets, `Config`, and ProRes 4444 / continuous overlay / PNG / GIF encoding. Zero UI or network dependencies. |
| `captions-client` | Unified `EditorAdapter` trait, standalone Control Protocol TCP JSON-line client (FilmCraft and EffectCraft), and live `ResolveStudioAdapter` connector (DaVinci Resolve Studio via Scripting API / `ResolvePython`). |
| `captions-app` | Desktop app `cadence` (`egui`/`eframe 0.38`, frameless window, translucent surface system, spring physics, `History<AppSnapshot>`, local transcription, and local AI Creative Direction), full CLI `cadence-cli`, and JSON-RPC 2.0 MCP server `cadence-mcp`. |

## Principles

1. **Single engine**: gallery cards, live preview (`Cue` and `Sequence`), and export all use the exact same `render_frame_with_words` pipeline.
2. **Determinism**: `render_frame_with_words(template, text, style, words, w, h, t, dur)` is a pure function; randomness derives from a fixed-`seed` hash.
3. **Units**: sizes in px at a 1080p reference resolution, scaling by `height / 1080`. Normalized positions (no forced clamping, enabling free positioning).
4. **Side-effect-free editing**: `Style::propagate_diff` applies only the fields actually changed by the user, preserving independent overrides on cues and words.
5. **One template = one module**: each of the 41 templates lives in `crates/captions-core/src/templates/<id>.rs` exposing `DEF: TemplateDef`.

## Key Modules in `captions-app`

- `main.rs` — main application, frameless window with integrated controls, `Cue`/`Sequence` preview, captions deck with word selector and on-demand mini editor, unified inspector (Global / Cue / Word), popovers, and initial AI setup modal.
- `ai_director.rs` — hardware detection (`HardwareInfo`), GGUF model management (`Qwen2.5 1.5B/3B/7B`) and `llama.cpp` runtime (`bin-vulkan` / `bin-cpu`), background downloads with progress and cancellation, local LLM direction (`--single-turn` with `-sysf`/`-f`), and instant heuristic engine.
- `transcribe.rs` — local word-level transcription via `faster-whisper` (with automatic preloading of CUDA cuBLAS/cuDNN libraries from the venv + CPU fallback, safe Flatpak portal file staging, and timeline audio track extraction/mixing).
- `ui_state.rs` — generic `History<T>` with continuous gesture grouping (drags/sliders) and configurable limit.
- `glass.rs`, `components.rs`, `motion.rs`, `theme.rs` — translucent design system, tactile controls, `scrub_label`, visual cubic Bézier curve editor, and spring animations with `reduce_motion` and `reduce_transparency` support.

## Timeline Insertion Pipeline

1. For each cue, render RGBA frames (`w×h`, `fps`) respecting `AnimGranularity` (`ByCue` or `ByWord`), cue overrides, and word overrides, piping via stdin to `ffmpeg` (`prores_ks -profile:v 4444 -pix_fmt yuva444p10le`) at `~/.local/share/cadence/renders/cue_NNNN_<hash>.mov`.
2. `file.import` (FilmCraft) / footage import (EffectCraft) → item ID.
3. `timeline.place {item, track, time}` on a **regular video** track.
4. Re-editing: removes the previous clip (`timeline.delete` / `edit.clear`) and inserts the new one at the exact same position, maintaining per-cue and per-editor tracking inside `.ccproj`.

## Local Storage

- Settings and presets: `~/.config/cadence/` (`config.json`, `presets/`).
- Data, renders, transcripts, and AI models: `~/.local/share/cadence/` (`renders/`, `transcripts/`, `tmp-audio/`, `ai/`).

## Next Evolutions

See [ROADMAP.md](ROADMAP.md) for the detailed plan covering the full CLI + MCP server (`cadence-mcp`), DaVinci Resolve (Studio + Free/FCPXML), Adobe Premiere Pro (UXP/CEP), and CapCut / Edits (continuous overlay).

Other docs: [PROTOCOL.md](PROTOCOL.md) · [TEMPLATES.md](TEMPLATES.md) · [UI.md](UI.md) · [TESTING.md](TESTING.md).
