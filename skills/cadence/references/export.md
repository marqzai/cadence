# Export caption files

Match the destination's `width`, `height`, and `fps` (CLI `--w`, `--h`, `--fps`). Cadence defaults to 1920×1080 at 30 fps. Video encoding requires FFmpeg on `PATH` or configured through `CADENCE_FFMPEG`. Use a fresh export directory or filename unless replacing the existing output was requested. Inspect the destination for partial output before retrying a failed export.

| Deliverable | `cadence_render_export` settings | CLI after `cadence-cli` |
| --- | --- | --- |
| FCPXML 1.10 timeline for Resolve Free or Studio | `format: "fcpxml"`, `out_path` is a directory | `render fcpxml <project> <dir> --json` |
| Individual ProRes 4444 alpha clips | `format: "mov"`, `out_path` is a directory | `render mov <project> <dir> --json` |
| PNG RGBA sequences | `format: "png"`, `out_path` is a directory | `render png <project> <dir> --json` |
| Continuous transparent overlay | `format: "overlay"`, `bg: "alpha"`, `out_path` ends in `.mov` | `render overlay <project> <file.mov> --bg alpha --json` |
| Continuous VP9 alpha overlay | `format: "overlay"`, `bg: "alpha"`, `out_path` ends in `.webm` | `render overlay <project> <file.webm> --bg alpha --json` |
| Continuous MP4 overlay | `format: "overlay"`, `bg: "green"` or `"black"`, `out_path` ends in `.mp4` | `render overlay <project> <file.mp4> --bg green --json` |

Every export needs `project_path`. For a single cue, use `cue_id` (CLI `--cue`) with MOV, PNG, or FCPXML. Continuous overlays always span the whole project from zero to the last cue end and contain captions without source footage or audio. For FCPXML, keep the timeline and its media together. The XML references absolute media paths, so an export moved to another path or machine may need relinking. For plain subtitles, use `cadence-cli project export-srt <project> <file.srt> --json`.

Check that the requested files exist and match the requested format.
