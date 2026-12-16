# Create or inspect a project

- Existing `.ccproj` → call `cadence_project_inspect` or `cadence-cli project inspect <project> --json`. Edit the existing project through Cadence's patch operations.
- Timed subtitles → call `cadence_project_create` with `project_path` and `srt_path` (or `srt_text` for inline SRT). With CLI, use `cadence-cli project new <project> --srt <file> --json`.
- Timed titles or caption text → pass `cues` as an array of `{start, end, text}` objects to `cadence_project_create`. Times are in timeline seconds. With CLI, write an SRT from the supplied timings and import it.

Use a fresh output path for new projects. SRT supplies cue timings. For a script without timing, use the supplied duration or placement instructions, or ask for the timing needed to synchronize it. Project creation accepts an initial template ID in `template` (CLI `--template`).
