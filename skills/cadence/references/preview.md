# Preview captions

Render a PNG via `cadence_render_preview_frame` with `project_path`, `out_path`, and `t` (CLI `render frame <project> --t <seconds> --out <file> --w <width> --h <height> --json`). Use a time inside an active cue. With `cue_id` (CLI `--cue`), `t` is relative to that cue's start. Match the delivery canvas and inspect the frame for wrapping and placement. For timing or motion reviews, sample several points across the cue or use a short rendered clip. Show the preview when requested and pause before delivery if the user asks to approve it first.
