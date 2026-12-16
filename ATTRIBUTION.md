# ATTRIBUTION.md — Cadence

## Project License

**Cadence** is licensed under the **GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`)**. See [LICENSE](LICENSE) for the full text.

---

## Bundled Fonts (SIL Open Font License 1.1)

The bundled font pack in `assets/fonts/` is distributed under the **SIL OFL 1.1** license (full texts in `assets/fonts/OFL-*.txt` and summary in [assets/fonts/COPYRIGHTS.txt](assets/fonts/COPYRIGHTS.txt)):

| Family | Copyright / Authorship | License |
|---|---|---|
| **Anton** | Copyright 2020 The Anton Project Authors (`googlefonts/AntonFont`) | SIL OFL 1.1 ([OFL-anton.txt](assets/fonts/OFL-anton.txt)) |
| **Bebas Neue** | Copyright 2019 The Bebas Neue Project Authors (`dharmatype/Bebas-Neue`) | SIL OFL 1.1 ([OFL-bebasneue.txt](assets/fonts/OFL-bebasneue.txt)) |
| **Caveat** | Copyright 2014 The Caveat Project Authors (`googlefonts/caveat`) | SIL OFL 1.1 ([OFL-caveat.txt](assets/fonts/OFL-caveat.txt)) |
| **Oswald** | Copyright 2016 The Oswald Project Authors (`googlefonts/OswaldFont`) | SIL OFL 1.1 ([OFL-oswald.txt](assets/fonts/OFL-oswald.txt)) |
| **Playfair Display** | Copyright 2017 The Playfair Display Project Authors (`clauseggers/Playfair-Display`), Reserved Font Name `"Playfair Display"` | SIL OFL 1.1 ([OFL-playfairdisplay.txt](assets/fonts/OFL-playfairdisplay.txt)) |
| **Poppins** | Copyright 2020 The Poppins Project Authors (`itfoundry/Poppins`) | SIL OFL 1.1 ([OFL-poppins.txt](assets/fonts/OFL-poppins.txt)) |
| **Roboto Mono** | Copyright 2015 The Roboto Mono Project Authors (`googlefonts/robotomono`) | SIL OFL 1.1 ([OFL-robotomono.txt](assets/fonts/OFL-robotomono.txt)) |

---

## Core Rust Libraries (Workspace)

Exact dependencies and locked versions are listed in [Cargo.lock](Cargo.lock). Key direct crates:

- **Desktop UI**: `egui`, `eframe`, `rfd`
- **Rendering and typography**: `tiny-skia`, `fontdb`, `harfrust`, `read-fonts`, `ttf-parser`, `gif`, `unicode-general-category`, `unicode-normalization`, `unicode-script`, `unicode-segmentation`
- **Serialization and error handling**: `serde`, `serde_json`, `thiserror`

---

## External Tools and Runtimes (Optional / Bundled)

- **FFmpeg** — ProRes 4444 encoding with alpha channel, continuous overlay video, and audio extraction (bundled in the Flatpak; native builds use the system binary or `CADENCE_FFMPEG`).
- **faster-whisper** — optional local transcription with word-level timestamps.
- **llama.cpp** and **Qwen2.5** models (GGUF) — optional local runtime and models downloaded on demand by the user for AI Creative Direction.

## Third-Party Trademarks

**FilmCraft**, **EffectCraft**, **DaVinci Resolve**, **Final Cut Pro**, **Adobe Premiere Pro**, and **CapCut** are trademarks of their respective owners and are referenced solely for compatibility and interoperability purposes.
