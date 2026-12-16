# Roadmap & Product Strategy — Cadence

This document consolidates the strategic product, distribution, and platform decisions along with the 4-phase technical plan to evolve **Cadence** into a complete ecosystem for kinetic captions, agent automation (CLI + MCP), and multi-editor integration.

---

## 1. Product Vision, Distribution, and Monetization

### Positioning
- **100% local and private**: word-level transcription (`faster-whisper`), AI creative direction (`llama.cpp` + quantized GGUF), and RGBA/ProRes 4444 rendering all run locally on the user's machine — no cloud fees, no server queues, and no uploading scripts to third parties.
- **Broad hardware compatibility**: runs smoothly on modest hardware (pure CPU) and automatically accelerates on dedicated/integrated GPUs (Vulkan for local LLM; CUDA with CPU fallback for Whisper).

### Target Platforms
- **Cross-platform (Linux → Windows + macOS)**:
  1. Consolidate the app on **Linux** (Flatpak / Flathub, `.deb`, and `.AppImage`).
  2. Package and distribute for **Windows** and **macOS** alongside **DaVinci Resolve** and **Adobe Premiere Pro** integrations, where the largest share of commercial editors operate.

### Commercial Strategy (Flexible Decision)
- **Current phase (Free public beta)**: distribute freely on Linux to validate adoption, gather real-world feedback, and stabilize integrations before locking in a pricing model.
- **Paths evaluated for v2 (cross-platform)**:
  - **Open-Core + One-Time Payment** *(recommended)*: a strong free edition (Flathub/GitHub with core templates, local transcription, and basic CLI) + a **Cadence Pro (one-time purchase, no subscription)** license unlocking the full viral template library, AI Creative Direction, Pro connectors (Resolve/Premiere/CapCut), and batch/MCP automation.
  - **Open alternatives**: Commercial lifetime license (with trial) or 100% Open Source with paid template packs / sponsorships.
- The technical architecture below is independent of the commercial model chosen.

---

## 2. Technical Roadmap (4 Phases)

Execution order designed to maximize immediate value and code reuse:

```
Phase 1: Full CLI + MCP Server (stdio)
   │   └─ Enables AI agents and headless automation using 100% of the current engine
   ▼
Phase 2: DaVinci Resolve (Linux + Windows + macOS)
   │   └─ Live connection (Resolve Studio Scripting API) + universal FCPXML bundle (Free & Studio)
   ▼
Phase 3: Adobe Premiere Pro (Windows + macOS)
   │   └─ UXP/CEP bridge plugin (localhost HTTP) + FCPXML/Premiere XML fallback
   ▼
Phase 4: CapCut Desktop & Edits Desktop (macOS)
       └─ Continuous sequence overlay video export (ProRes/HEVC/WebM alpha or green/black chroma)
```

---

## 3. Phase 1 — Full CLI (`cadence-cli`) + MCP Server (`cadence-mcp`) ✅ *(Implemented)*

### Design Principle
- **Full parity with the GUI operating on `.ccproj` projects**, with structured `--json` output across all commands.
- **No built-in Creative Direction in CLI/MCP**: when an AI agent (Antigravity, Claude, Cursor, n8n, etc.) drives Cadence via MCP or CLI, **the agent itself is the creative director** — it reads the word-timestamped transcript, decides the 3-level visual direction (Global, Cue, Word), inspects rendered frames if needed, and triggers rendering/delivery.

### `cadence-cli` Commands

| Group | Command | Description |
|---|---|---|
| **Discovery** | `templates [--json]` | Lists all 41 templates with `id`, `name`, `description`, `params`, and defaults. |
| | `curves [--json]` | Lists all 18 cubic Bézier curve presets with `p1`/`p2` control points. |
| | `fonts [--bundled-only] [--json]` | Lists bundled OFL fonts and system-installed families. |
| | `presets list\|apply <name>` | Lists or applies saved user presets. |
| **Transcription** | `transcribe <audio> --out <proj.ccproj> [--model light\|balanced\|accurate] [--lang auto\|pt\|en] [--grouping word\|phrases\|segments] [--json]` | Transcribes local audio with word-level timestamps and writes `.ccproj` (or outputs `TranscriptRecord` JSON). |
| **Project (`.ccproj`)** | `project new <proj.ccproj> [--template <id>] [--srt <file.srt>]` | Creates a new `.ccproj` project. |
| | `project inspect <proj.ccproj> [--json]` | Returns the full project: global style, cues, word timestamps, and active overrides. |
| | `project set-global <proj.ccproj> --patch <json>` | Updates template and/or global `Style` fields (font, color/gradient, size, weight, case, outline, shadow, position, curve, `anim_granularity`). |
| | `project set-cue <proj.ccproj> --cue <id> --patch <json>` | Updates text, `start`/`end`, cue template, and/or cue `Style`. |
| | `project set-word <proj.ccproj> --cue <id> --word <idx> --patch <json>` | Applies an override to a specific word (template, font, color/gradient, scale, weight, italic, case, curve, `emphasis`, `dx`/`dy`, rotation). |
| | `project regroup <proj.ccproj> --ranges <json>` | Regroups cues from word-level timestamps without losing sync. |
| | `project export-srt <proj.ccproj> <out.srt>` | Exports project captions to SRT. |
| **Rendering** | `render frame <proj.ccproj> --t <sec> [--cue <id>] --out <frame.png> [--w --h]` | Renders a single PNG frame (ideal for visual inspection by multimodal agents). |
| | `render mov <proj.ccproj> <out_dir> [--cue <id>] [--w --h --fps]` | Renders per-cue ProRes 4444 (`.mov` with alpha) clips. |
| | `render png <proj.ccproj> <out_dir> [--cue <id>] [--w --h --fps]` | Renders per-cue PNG RGBA frame sequences. |
| | `render overlay <proj.ccproj> <out.mov\|.mp4\|.webm> [--bg alpha\|green\|black] [--w --h --fps]` | Renders a single continuous overlay video for the entire sequence. |
| **Editors** | `editor tracks --editor film\|effect\|resolve\|premiere [--port P] [--token T] [--json]` | Lists available video and audio tracks in the active timeline. |
| | `editor push <proj.ccproj> --editor film\|effect\|resolve\|premiere [--cue <id>] [--placement srt\|playhead\|start] [--track auto\|new\|<id>]` | Renders and pushes clips directly to the editor timeline. |

### MCP Server (`cadence-mcp`)
- Lightweight Rust binary (`crates/captions-app/src/bin/mcp.rs` or `cadence-cli mcp` subcommand) communicating via **JSON-RPC 2.0 over `stdio`** (Model Context Protocol specification).
- **Exposed MCP tools**:
  - `cadence_list_templates` — catalog of all 41 templates + parameter schemas.
  - `cadence_list_curves` — 18 cubic Bézier curve presets.
  - `cadence_list_fonts` — bundled OFL and system fonts.
  - `cadence_transcribe_audio` — transcribes local audio with word-level timestamps and writes/updates `.ccproj`.
  - `cadence_project_create` — creates `.ccproj` from an SRT file or cue list.
  - `cadence_project_inspect` — reads the full project (cues, words, timestamps, styles).
  - `cadence_project_update_global` — applies a template and global `Style` patch.
  - `cadence_project_update_cue` — applies patches to one or more cues (batch support in a single call to minimize round-trips).
  - `cadence_project_update_words` — applies batch patches to specific words (`[{cue_id, word_index, patch}]`).
  - `cadence_project_regroup_cues` — regroups cues using word-level timestamps.
  - `cadence_render_preview_frame` — renders a PNG frame at `t` and returns its file path for visual inspection.
  - `cadence_render_export` — exports alpha `.mov` clips, PNG sequences, FCPXML bundles, or continuous overlay video.
  - `cadence_editor_list_tracks` / `cadence_editor_push` — lists tracks and pushes clips to the connected editor timeline.

---

## 4. Phase 2 — DaVinci Resolve Integration (Linux, Windows, and macOS) ✅ *(Implemented)*

### Dual Architecture (Studio + Free)

1. **Live Connection — DaVinci Resolve Studio (Scripting API)**
   - Lightweight Python bridge using `DaVinciResolveScript` (`RESOLVE_SCRIPT_API` / `RESOLVE_SCRIPT_LIB` / `PYTHONPATH` auto-detected at `/opt/resolve/Developer/Scripting` on Linux, `%PROGRAMDATA%\Blackmagic Design\...` on Windows, and `/Library/Application Support/Blackmagic Design/...` on macOS).
   - **Read**: inspects the active project, current timeline (resolution, FPS, start timecode, playhead), and audio tracks (`GetItemListInTrack("audio", idx)` → `GetMediaPoolItem().GetClipProperty("File Path")`, `Start`, `End`, `LeftOffset`) to transcribe directly from the timeline.
   - **Insert**: creates a `Cadence` bin in the Media Pool, imports ProRes 4444 `.mov` clips (or DNxHR 444 alpha on Windows) via `mediaPool.ImportMedia(...)`, and places them at exact timecodes via `mediaPool.AppendToTimeline([{mediaPoolItem, recordFrame, trackIndex, mediaType: 1}])`.
   - **Re-edit**: replaces existing clips at the same `recordFrame` while maintaining the link in `.ccproj`.

2. **Universal Export — FCPXML 1.10 + Alpha Clips Bundle (Resolve Free & Studio)**
   - Since **DaVinci Resolve Free** restricts external connections over the Scripting API, Cadence exports a folder containing:
     - Alpha-channel `.mov` clips (ProRes 4444 / DNxHR 444);
     - A `cadence_timeline.fcpxml` file with every `<asset>` and `<asset-clip>` placed at exact timecodes (with gaps filled by `<gap>`).
   - The user simply imports `cadence_timeline.fcpxml` into Resolve Free (or Studio, Final Cut Pro, Premiere Pro) and the entire caption track drops in frame-accurately.

---

## 5. Phase 3 — Adobe Premiere Pro Integration (Windows and macOS)

### Hybrid Architecture (Bridge Plugin + XML Fallback)
1. **UXP (Premiere Pro 25+) / CEP (legacy compatibility) Bridge Plugin**:
   - Minimalist extension installed in Premiere Pro exposing a local HTTP/WebSocket server (`127.0.0.1:<port>` with session token, following the same security model as `captions-client`).
   - **Endpoints**:
     - `sequence.inspect` — resolution, FPS, playhead, video tracks, and audio tracks with file paths and timeline in/out points.
     - `media.import` — imports ProRes 4444 alpha `.mov` clips into the `Cadence` bin.
     - `timeline.place` / `timeline.replace` — inserts or replaces clips on the selected video track at the exact timecode.
2. **Universal Fallback (No Plugin)**:
   - Export of the **FCPXML / Final Cut Pro 7 XML (`xmeml`) + alpha `.mov` clips** bundle built in Phase 2, allowing direct import into Premiere without installing any extension.

---

## 6. Phase 4 — CapCut Desktop & Edits Desktop

Because **CapCut Desktop** (Windows/macOS) and **Edits Desktop** (currently macOS-only) do not expose stable public timeline APIs, integration prioritizes **100% version-independent reliability**:

### Continuous Overlay Video Export
- New render mode in `captions-core::encode`: renders the **entire sequence from `0.0` to `max_end`** into a single continuous video file, honoring all Global, Cue, and Word overrides while keeping non-caption intervals clean.
- **Ready-to-use output profiles**:
  - **Transparent (CapCut Desktop & Edits Desktop on macOS)**:
    - `ProRes 4444 (.mov)` (`yuva444p10le`);
    - `HEVC with Alpha (.mov)` (native and ultra-lightweight on macOS for Edits Desktop and CapCut Desktop);
    - `WebM VP9 Alpha (.webm)` (`yuva420p`) — much smaller cross-platform files.
  - **Green Chroma Key (`#00FF00`) in H.264 MP4**: universal fallback when an editor or pipeline prefers standard H.264 (drop as an overlay layer and enable Chroma Key in one click).
  - **Black Background (`#000000`) in H.264 MP4**: fast alternative for **Screen / Lighten / Add** blend modes when text is bright.

---

## 7. Unified Editor Abstraction (`EditorAdapter`)

To keep the codebase clean as new editors are added, `captions-client` exposes a shared trait:

```rust
pub trait EditorAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn inspect_sequence(&self) -> Result<SequenceInfo, ClientError>;
    fn import_clip(&self, path: &Path) -> Result<String, ClientError>;
    fn place_clip(&self, req: PlaceClipRequest) -> Result<PlacedClip, ClientError>;
    fn remove_clip(&self, clip_ref: &ClipRef) -> Result<(), ClientError>;
}
```

Implementations:
- `FilmCraftAdapter` (implemented — Control Protocol TCP)
- `EffectCraftAdapter` (implemented — Control Protocol TCP)
- `ResolveStudioAdapter` (Phase 2 — Resolve Scripting API)
- `PremiereBridgeAdapter` (Phase 3 — UXP/CEP bridge plugin)
- Universal offline exporters: `FcpxmlExporter` (Phase 2), `OverlayVideoExporter` (Phase 4).

---

## 8. Cross-Platform Packaging and Distribution

| Platform | Formats | Notes |
|---|---|---|
| **Linux** | Flatpak (Flathub), `.deb`, `.rpm`, `.AppImage` | Flatpak 25.08 runtime validated; packaging scripts live in `packaging/`. |
| **Windows** | `.msi` / `.exe` installer + portable `.zip` | Bundled or detected `ffmpeg.exe`; on-demand `llama.cpp` Windows Vulkan/CPU. |
| **macOS** | Universal `.dmg` (ARM64 + Intel) | Native Metal acceleration in `llama.cpp`; bundled `ffmpeg` or via Homebrew. |
