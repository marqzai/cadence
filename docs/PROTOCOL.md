# Control Protocol (FilmCraft 9886 / EffectCraft 9877)

Transport: TCP `127.0.0.1:<port>`, one JSON object per line (1 MiB limit). Editors must be launched with `--control <port>` and the `FILMCRAFT_CONTROL_TOKEN` / `EFFECTCRAFT_CONTROL_TOKEN` environment variable (64-char hex).

## Frames

Request: `{"id": N, "method": "...", "params": {...}, "token": "..."?}`
Response: `{"id": N, "ok": true, "result": ..., "error": null}`

## Authentication

1. Send `{"method":"auth","params":{"token":T}}`.
2. If the server replies `"unknown method"` / `"already authenticated"` → no per-frame token required.
3. If it replies `"control authentication failed"` (legacy protocol, e.g., FilmCraft 0.21.1) → include `token` at the top level of every frame.
4. Verify with `engine.commands`.

## Methods Used

| Method | Usage |
|---|---|
| `engine.commands` | validate connection / list commands |
| `engine.execute {command, params}` | execute any command |

Before updating a clip, the panel queries `sequence.inspect` and `project.inspect` in FilmCraft, or `comp.info` and `project.summary` in EffectCraft. It verifies the timeline identifier, saved project path, and the clip and media IDs and names; any mismatch aborts the push. Older `.ccproj` projects are bound to the target once this check succeeds. For unsaved editor projects, the path is unavailable, so identity relies on the IDs and names returned by the editor.

## FilmCraft Commands

| Command | Params |
|---|---|
| `file.import` | `{"paths":[str]}` |
| `timeline.place` | `{"item":id,"track":"V2"\|"new","time":ticks\|"seconds":f64,"insert":false}` |
| `timeline.delete` | `{"clips":[id]}` |
| `sequence.addTracks` | `{"video":n}` |
| `sequence.settings` / `inspect sequence` | sequence resolution and fps |
| `playhead.set` | `{"seconds":f64}` |

FilmCraft 0.21.1 does not recognize `auth`: it replies `control authentication failed` without an `id` and closes the connection; the client reconnects and sends `token` on every frame. If the engine is still starting up, the client retries `engine.commands` for up to 20 seconds. Verified responses: `file.import → {items:[id]}`, `timeline.place → {clips:[id]}`, `sequence.inspect → {settings, playhead(ticks 254016000000/s), video:[tracks]}`.

## EffectCraft Commands

`file.import → {items:[id]}`, `file.interpretFootage {item, alpha:"straight"}`, `layer.addItem {item,time,index:1} → {layer:id}`, `edit.clear {layers:[id]}`, `comp.info`, `comp.new` (automatically created if there is no active composition).

## Errors

`ok:false` → `ClientError::Remote(msg)`. Connection drop after sending → `OutcomeUnknown` (the command may have been applied; the app prompts the user to inspect the timeline before retrying).
