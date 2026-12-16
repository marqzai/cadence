@AGENTS.md

## Notes for Claude Code

- Use `AGENTS.md` as the single source of truth for architecture, fixed decisions, and project conventions.
- Validate Rust changes with `cargo test --workspace` before finishing a task.
- Never modify repositories or Flatpak packages of external editors (FilmCraft, EffectCraft, DaVinci Resolve).
- The project's local MCP server is configured in `.mcp.json` (`cadence-mcp`).
