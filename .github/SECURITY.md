# Security Policy — Cadence

## Supported Versions

Because Cadence is in active development (`0.x`), only the primary branch (`main`/`master`) and the latest release receive security fixes.

## Reporting a Vulnerability

**Do not open public issues** for security vulnerabilities.

Use **GitHub Security Advisories** (*Security → Report a vulnerability*) on the repository to submit a private report with:

- A clear description of the issue and potential impact;
- Reproduction steps or a minimal proof of concept;
- Affected version/commit and environment (OS, Flatpak/native, FFmpeg/editor version).

We aim to acknowledge reports within **72 hours** and coordinate a fix prior to public disclosure.

## Cadence Security Model

- **100% local execution**: Cadence never sends audio, `.ccproj` projects, or telemetry to external servers.
- **Control Protocol (FilmCraft / EffectCraft)**: listens only on loopback (`127.0.0.1`) and requires authentication with a 64-character hex token (`FILMCRAFT_CONTROL_TOKEN` / `EFFECTCRAFT_CONTROL_TOKEN`). Never share or commit real tokens.
- **External subprocesses**: `ffmpeg`, `faster-whisper`, `llama.cpp`, and the DaVinci Resolve Python bridge are invoked locally without an intermediate shell; custom paths can be configured via environment variables documented in [.env.example](../.env.example).
- **On-demand downloads**: GGUF models and `llama.cpp` binaries are downloaded only upon explicit user action in the Creative Direction UI.
