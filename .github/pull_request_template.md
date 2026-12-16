## Summary

<!-- Describe what changed and why. -->

## Type of Change

- [ ] Bug fix (`fix`)
- [ ] New feature (`feat`)
- [ ] Template / render engine (`templates`)
- [ ] Editor integration / CLI / MCP (`cli` / `mcp` / `editor`)
- [ ] Refactor / internal improvement (`refactor`)
- [ ] Documentation / configuration (`docs` / `chore`)

## How to Test

<!-- Commands or steps run to validate the change. -->

```bash
cargo test --workspace
```

## Checklist

- [ ] `cargo check --workspace --all-targets` and `cargo test --workspace` pass locally
- [ ] `crates/captions-core` remains free of UI and network dependencies
- [ ] Added/modified animations are deterministic (`render_frame_with_words`) and have updated previews (if applicable)
- [ ] `.ccproj` / `Style` changes maintain parity across GUI, `cadence-cli`, and `cadence-mcp` (if applicable)
- [ ] Relevant documentation updated (`README.md`, `AGENTS.md`, `docs/*`)
- [ ] No secrets, real tokens, or personal local paths included
