# Contributing to Cadence

Thank you for your interest in contributing to **Cadence**! Before opening a Pull Request, please read [AGENTS.md](AGENTS.md), [README.md](README.md), and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) to understand the locked design decisions and workspace architecture.

## Prerequisites

- **Rust** (stable, `edition = "2021"`).
- **System dependencies (Linux)**:
  ```bash
  sudo apt-get install -y pkg-config ffmpeg fonts-dejavu-core \
    libfontconfig1-dev libxkbcommon-dev libwayland-dev libx11-dev libgl-dev
  ```
- Alternatively, use Docker: `docker compose run --rm test`.

## Contribution Workflow

1. Create a descriptive branch from `main`/`master` (e.g., `feat/new-template`, `fix/srt-bom`, `docs/mcp-examples`).
2. Keep changes focused and atomic.
3. Validate locally:
   ```bash
   cargo check --workspace --all-targets
   cargo test --workspace
   cargo clippy --workspace --all-targets
   ```
4. If you added or modified templates in `crates/captions-core/src/templates/`, regenerate the previews:
   ```bash
   cargo run --release -p captions-core --example previews
   ```
5. Open a Pull Request and complete the checklist in the PR template.

## Project Guidelines

- **Architecture**: keep `crates/captions-core` free of UI and network dependencies.
- **Determinism**: every animation in `render_frame_with_words` must be a pure function of `t` (use a fixed `seed` for any pseudo-random variation).
- **GUI / CLI / MCP parity**: changes to the `.ccproj` format or the `Style` model must continue working consistently across `cadence`, `cadence-cli`, and `cadence-mcp`.
- **Editor boundary**: never modify repositories or Flatpaks of external editors (FilmCraft, EffectCraft, DaVinci Resolve).
- **Language**: all code, identifiers, technical comments, documentation, issues, PRs, and JSON keys are in **English**; the desktop application UI supports **English** and **Portuguese**.
- **Security and privacy**: never include real tokens, personal paths, or telemetry. See [.github/SECURITY.md](.github/SECURITY.md).

## License

By contributing, you agree that your contributions will be licensed under **AGPL-3.0-or-later** (see [LICENSE](LICENSE)).
