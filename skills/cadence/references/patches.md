# Cadence project patches

Inspect the project for cue IDs with `cadence_project_inspect` (CLI `project inspect <project> --json`). Patch the requested scope with `cadence_project_update_global`, `cadence_project_update_cue`, or `cadence_project_update_words` (CLI `project set-global`, `set-cue`, or `set-word`). Read the project back to verify the changed fields. The patch parser can ignore unknown style keys.

Discover template IDs and parameters with `cadence_list_templates` (CLI `templates --json`), and use `cadence_list_fonts` and `cadence_list_curves` (CLI `fonts --json` and `curves --json`) for supported values.

## Global and cue styles

Global or cue patches accept `font_family`, `size` in pixels at 1080p, `fill` such as `"#FFD700"`, `pos` as the normalized `[x, y]` block center, `max_width_frac`, `max_lines`, and `max_words_per_line` (zero wraps automatically by width). Look up exact fonts, curves, and template `params` in the installed catalogs. Use `ByCue` or `ByWord` for `anim_granularity`. To remove a stroke or shadow, set the field to `null`.

Use `"propagate": true` on a global patch when changing shared properties across existing cue styles. It updates cue fields that still match the previous global values. Different cue values and word overrides can continue to affect the result. When switching an existing project to a different template, add `"reset_defaults": true` only if the new template should start from its default style. Explicit cue templates and styles still apply. For a cue, `"template": null` or `"style": null` restores the corresponding project default.

```bash
cadence-cli project set-global "$project" --patch '{"pos":[0.5,0.82],"max_width_frac":0.8,"max_lines":2,"propagate":true}' --json
cadence-cli project set-cue "$project" --cue "$cue_id" --patch '{"style":{"fill":"#FFD700"}}' --json
```

## Text, timing, and words

- A cue patch takes `text`, `start`, and `end`. Cue times are timeline seconds. For a spelling fix within a timed cue, prefer patching the individual `word`. This keeps the word's timecode and updates the cue text. A cue text edit associates existing word timings and overrides by position. After inserting, deleting, or reordering words, inspect alignment and use corrected timings or retranscribe as needed.
- A word patch takes `start` and `end` in **seconds relative to the cue start**. Use the cue's ID and the zero-based index of the word within that cue. `emphasis`, `color`, `scale`, and `break_before` are useful for local edits. For SRT-backed cues without spoken word timings, any synthesized timings are evenly spaced when words are materialized. Use actual transcription for speech sync.
- To regroup, use `cadence_project_regroup_cues` (CLI `project regroup <project> --ranges <json> --json`). `ranges` uses the flattened word list in project cue order. For a full reflow, send contiguous zero-based ranges with exclusive ends that cover every word once. For example, `[[0,3],[3,6]]` covers six words. Cadence preserves word overrides and timing while rebuilding cues. Inspect the new IDs and reapply any required cue-level styles and template overrides. Existing clips remain in the live editor under their old cue IDs. Coordinate their replacement before pushing the new cues.

```bash
cadence-cli project set-word "$project" --cue "$cue_id" --word "$word_index" --patch '{"emphasis":true,"color":"#FFD700"}' --json
```

With MCP, pass `patch` as an object. `cadence_project_update_cue` accepts a single `cue_id` and `patch`, or `updates` entries containing both. `cadence_project_update_words` accepts `updates` entries with `cue_id`, `word_index`, and `patch`. For CLI, pass JSON directly or use `--patch @patch.json`.

## Saved presets

`cadence-cli presets list --json` reads the local user's saved presets. `cadence-cli presets apply <name> <project> --json` replaces the project template and global style with the preset. Existing cue-level template and style overrides continue to apply.
