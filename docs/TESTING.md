# Testing

`cargo test --workspace`.

- **SRT**: parser (comma/dot, BOM, CRLF, multiline, missing indices) and round-trip writer.
- **Layout**: width wrapping, `max_lines`, `max_words_per_line`, Unicode/diacritics.
- **Templates (41)**: for every template, (a) determinism: two renders at the same `t` are byte-identical; (b) frame at `t=dur` is non-empty (text visible at end of entrance); (c) frame at `t=0` differs from final frame; (d) no panic on empty text, 1 character, 3 lines, or emoji.
- **Patches / FCPXML / MCP**: 3-level partial patch application (`patch.rs`), regrouping while preserving words, FCPXML 1.10 export (`fcpxml.rs`), and the `cadence-mcp` JSON-RPC 2.0 protocol.
- **Client**: mock TCP server covering modern `auth`, legacy per-frame token protocol, remote errors, import + place + delete.
- **Push**: mock servers for both editors verify insertion, independent bindings, no-op re-push when unchanged, and replacement after timing changes.
- **Encoder**: renders 5 frames and validates with `ffprobe` that the `.mov` is ProRes with alpha (skipped if `ffmpeg` is absent); simulates early exit and high stderr volume to confirm previous targets are preserved and export never deadlocks.
- **Presets/Project**: JSON round-trip.
- **Editor smoke tests**: insertion and replacement in isolated instances with temporary projects using FilmCraft 0.21.1 and EffectCraft 0.26.0.
- **Installed Flatpak panel**: UI-driven connection and insertion on both editors in an isolated graphical session (160×90, 10 fps); cue update also exercised in EffectCraft. Tests do not cover all display configurations or editor versions.
