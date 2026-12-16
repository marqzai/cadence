---
name: cadence
description: Use Cadence to transcribe local media, create or edit kinetic captions and animated titles in .ccproj projects, preview styles, export caption assets, or place captions on FilmCraft, EffectCraft, and DaVinci Resolve timelines.
---

# Cadence

Use the connected Cadence MCP tools or `cadence-cli --json`. Use absolute paths and serialize writes to the same `.ccproj`. An MCP result with `isError: true` is a failed call. Read successful results from `structuredContent` or the JSON text result.

Open only the references needed for the requested work:

- [Projects](references/projects.md) for existing projects, SRT imports, or timed titles.
- [Transcription](references/transcription.md) for local audio or video.
- [Patches](references/patches.md) for styles, text, timing, regrouping, or presets.
- [Preview](references/preview.md) for frame checks and approval.
- [Export](references/export.md) for rendered files, FCPXML, or SRT.
- [Live timelines](references/timeline.md) for placing or replacing clips in an editor.
- [Runtime](references/runtime.md) if the MCP tools and CLI are unavailable.

Return the requested files or verified editor result.
