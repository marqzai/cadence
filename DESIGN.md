# DESIGN.md — Cadence

This document defines the visual system, design tokens, typography, control geometry, and motion principles of the **Cadence** desktop interface (`crates/captions-app/src/{theme,glass,components,motion}.rs`).

## Visual Principles

1. **Preview-first post-production studio**: neutral, translucent surfaces keep full focus on the video and captions being edited.
2. **Optical Glass with real accessibility**: panels and popovers use translucent layers with specular borders (`specular_top`/`specular_bottom`), Fresnel rim (`fresnel_rim`), and subtle chromatic dispersion (`dispersion_cool`/`dispersion_warm`), degrading gracefully when `reduce_transparency` is enabled.
3. **Concentric, full-radius geometry**: interactive controls use consistent pill/rounded capsules and concentric radii (`concentric_radius(outer, inset)`) to preserve optical alignment between containers and inner elements.
4. **Tactile feedback and purposeful motion**: spring transitions (`motion.rs`), draggable scrub labels (`scrub_label`), and `Shift` precision mode (5× finer control in the curve editor), respecting `reduce_motion`.

## Color Tokens (`theme.rs`)

Cadence supports **Dark Mode** (studio default) and **Light Mode**.

| Token | Dark Mode (`Palette::dark`) | Light Mode (`Palette::light`) | Usage |
|---|---|---|---|
| `bg_canvas` | `#0A0B10` | `#EEF0F6` | Base window background |
| `bg_surface` | `#101219` | `#F8F9FC` | Primary panels |
| `bg_elevated` | `#181C26` | `#FFFFFF` | Elevated cards and opaque fallback |
| `text_primary` | `#F5F7FC` | `#10131C` | Headings, values, and primary text |
| `text_secondary` | `#A4ACC0` | `#4C5466` | Labels and metadata |
| `text_tertiary` | `#737B91` | `#70788C` | Placeholders and helper text |
| `accent` | `#0A84FF` | `#007AFF` | Primary action, selection, and focus |
| `accent_rose` | `#FF375F` | `#EB2652` | Creative highlights / emphasis |
| `success` | `#30D158` | `#18A03E` | Editor connected, render complete |
| `warning` | `#FFD60A` | `#C67A00` | Layout, font, or fallback warnings |
| `danger` | `#FF453A` | `#E02E26` | Errors and destructive actions |

Translucent surfaces (`bg_glass`, `bg_glass_strong`, `bg_glass_recessed`, `bg_control`) use non-premultiplied RGBA defined in `crates/captions-app/src/theme.rs`.

## Spacing, Heights, and Radii

- **Modular spacing scale (`pt`)**: `XXS = 2`, `XS = 4`, `SM = 8`, `MD = 12`, `LG = 16`, `XL = 24`.
- **Control metrics (`pt`)**:
  - Primary: `36` (`CONTROL_HEIGHT_PRIMARY`)
  - Standard: `32` (`CONTROL_HEIGHT`)
  - Compact: `26` (`CONTROL_HEIGHT_SM`)
  - Badge/Pill: `22` (`BADGE_HEIGHT`)
  - Default internal padding: `14 × 6` (`CONTROL_PAD_X`, `CONTROL_PAD_Y`)
- **Corner radii (`pt`)**:
  - Container/Window: `20` (`RADIUS_CONTAINER`)
  - Card / Standard control: `16` (`RADIUS_CARD`, `RADIUS_CONTROL`)
  - Compact: `12` (`RADIUS_COMPACT`)
  - Capsule: `999` (`RADIUS_CAPSULE`)

## Typography

### Interface (embedded UI fonts via `install_fonts`)
- **Proportional**: `Poppins` (`Regular` and `"bold"` family using `Poppins Bold`).
- **Monospace** (timecodes, numeric values, FPS, coordinates): `Roboto Mono`.

### Caption Templates (bundled OFL pack + system fonts)
- Bundled in `assets/fonts/`: `Poppins`, `Playfair Display`, `Anton`, `Bebas Neue`, `Oswald`, `Caveat`, `Roboto Mono`.
- All TrueType/OpenType/Type 1 fonts installed on the system are discovered via `fontdb` with instant search.

## Screen Architecture and Interaction

- **Frameless window** with integrated top-bar controls (editor status and connection, target track, resolution/FPS, search, and quick actions).
- **Template gallery (41 cards)**: grid of pre-rendered looping GIFs (`assets/previews/<id>.gif`, 256×144, 20 fps), animating only visible cards, with favorites (`★`) and search.
- **Live preview**: switch between `Cue` (looping selected cue) and `Sequence` (full timeline), play/pause/scrub, and selectable backdrop (`Alpha`, `Dark`, `Light`).
- **Captions & words deck**: cue editing, word selector with on-demand mini editor, and word-identity preservation when editing SRT.
- **Unified 3-level inspector**: clear switching between **Global**, **Cue**, and **Word**, including a visual cubic Bézier curve editor (18 presets + fine control with `Shift`) and granularity selector (`ByCue` | `ByWord`).

## Related References

- [docs/UI.md](docs/UI.md) — functional breakdown of the interface and state persistence.
- [docs/TEMPLATES.md](docs/TEMPLATES.md) — template catalog and typographic conventions.
- [crates/captions-app/src/theme.rs](crates/captions-app/src/theme.rs) — canonical token implementation.
