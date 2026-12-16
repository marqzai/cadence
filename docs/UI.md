# UI (egui)

Single window, dark theme by default, 3 main regions:

1. **Top bar**: target editor (FilmCraft/EffectCraft, connected/disconnected indicator, Connect/Launch button), target track, resolution/fps (auto from sequence, override), template search.
2. **Left – Templates**: card grid with auto-looping GIFs (only visible cards animate), favorites (`★`), favorites filter.
3. **Center/Right – Editor**:
   - Large live preview (real engine) with play/pause/scrub.
   - Text: multiline box; **Full caption** or **Cue** mode (selects a single cue).
   - Style: font (system TrueType, OpenType, and Type 1 fonts + bundled OFL pack, with search), size, color/gradient, outline, shadow, alignment, position, max width, lines (1–3), words/line, letter spacing, line height, speed, entrance/exit duration, template parameters.
   - **Cues**: list (in/out time, text), import `.srt`, add/remove/edit, export `.srt`.
   - **Edit style**: choose project default or selected cue; controls, cards, and preview reflect the same scope. The selected cue has its own multiline text field.
   - Presets: save/apply/duplicate/delete/import/export JSON (in the config directory below).
     Duplicates and imports with colliding names receive distinct names; saving with the same name updates that preset, and errors appear in the footer.
   - Actions: **Render and insert all**, **Insert/update cue** (re-renders only the selected cue and replaces its clip), **Placement**: playhead / start / SRT times.
4. **Footer**: render and insertion log/progress. During video or PNG generation, periodically reports completed frames per cue.

Persisted state: `config.json` and `presets/` live in `${XDG_CONFIG_HOME:-~/.config}/cadence/` natively and in `~/.var/app/io.github.marqzdt.Cadence/config/cadence/` inside the Flatpak. The `.ccproj` project stores cues, styling, and cue→clip mappings.

Projects are saved via atomic replacement. When opening older projects, existing caption and clip IDs are preserved; duplicate IDs across captions are rejected as ambiguous.

When editing full SRT text, the panel preserves cue identity and styles whenever matching is unambiguous. If a cue with a placed clip is removed or cannot be matched safely, the panel warns the user: the existing clip remains on the timeline and must be removed there if desired.

Full-text edits remain pending until **Apply text**. While edits are pending, save, open, export, and push are disabled; use **Discard changes** to exit without applying. Invalid SRT remains in the editor for correction.
