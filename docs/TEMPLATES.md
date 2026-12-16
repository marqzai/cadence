# Templates (41)

Each template receives: text (1–3 wrapped lines), shared `Style`, optional per-word metadata (`words` with timestamps and overrides), and template-specific parameters. Time `t ∈ [0, dur]`; `p_in = clamp(t / (dur · in_frac))`; `speed` multiplies animation speed.

Shared parameters (`Style`): font, weight (`300..900`), regular/bold/italic, case (`Original`, `Capitalize`, `UPPERCASE`, `lowercase`), size, color/gradient with opacity, outline (`Inner`/`Center`/`Outer`), shadow (`blur`, `opacity`, `x`, `y`), alignment, X/Y position, max width, max lines, max words/line, letter spacing, line height, `in_frac`, `out_frac`, `speed`, `curve` (18 cubic Bézier presets + custom), `anim_granularity` (`ByCue` / `ByWord`), and `seed`.

| # | id | Name | Description | Custom parameters |
|---|---|---|---|---|
| 1 | `typewriter` | Typewriter | Letters appear sequentially with a blinking cursor. | `cursor`, `cursor_blink` |
| 2 | `mask_rise` | Mask Rise | Each line rises up from behind a mask. | `stagger` |
| 3 | `scramble_decode` | Scramble Decode | Random characters decode into the final text. | `charset` |
| 4 | `gradient_flow` | Gradient Flow | An animated gradient sweeps across the text. | `color1`, `color2`, `color3`, `flow_speed`, `angle` |
| 5 | `word_stagger` | Word Stagger | Words enter in cascade with fade and upward motion. | `stagger`, `rise` |
| 6 | `blur_in` | Blur In | Blurred text sharpens into focus. | `blur_radius` |
| 7 | `letter_bounce` | Letter Bounce | Letters drop and bounce in cascade. | `height`, `stagger` |
| 8 | `marker_highlight` | Marker Highlight | A highlighter stroke sweeps behind the words. | `marker_color`, `marker_alpha` |
| 9 | `number_count_up` | Number Count-up | The first number in the text counts up from 0 to its value. | — |
| 10 | `rotating_word` | Rotating Word | A word inside `[a\|b\|c]` cycles vertically. | `interval` |
| 11 | `reveal` | Reveal | Directional wipe reveals the text. | `direction` |
| 12 | `tracking_expand` | Tracking Expand | Letter spacing expands in with a fade. | `start_tracking` |
| 13 | `outline_to_fill` | Outline to Fill | Text outline draws on first, then fills in. | `outline_width` |
| 14 | `rgb_glitch` | RGB Glitch | Separated RGB channels with displaced horizontal slices. | `intensity` |
| 15 | `wave` | Wave | Letters undulate continuously in a wave. | `amplitude`, `wavelength`, `frequency` |
| 16 | `letter_flip` | Letter Flip | Letters flip along the horizontal axis in cascade. | `stagger` |
| 17 | `slide_left_blur` | Slide To Left with Blur Reveal | Slides left while sharpening into focus. | `distance`, `blur_radius` |
| 18 | `slide_right_blur` | Slide To Right with Blur Reveal | Slides right while sharpening into focus. | `distance`, `blur_radius` |
| 19 | `slide_top_blur` | Slide To Top with Blur Reveal | Slides upward while sharpening into focus. | `distance`, `blur_radius` |
| 20 | `slide_bottom_blur` | Slide To Bottom with Blur Reveal | Slides downward while sharpening into focus. | `distance`, `blur_radius` |
| 21 | `squiggle_underline` | Squiggle Underline | A wavy underline draws beneath the text. | `underline_color`, `amplitude`, `wavelength` |
| 22 | `extrude_3d` | 3D Extrude | Stacked layers give 3D depth to the text. | `extrude_color`, `depth` |
| 23 | `zoom_punch` | Zoom Punch | High-scale punch-in with impact shake. | `punch`, `shake` |
| 24 | `strike_replace` | Strike & Replace | Use `old\|new`: the old text is struck through and replaced. | `strike_color` |
| 25 | `split_halves` | Split Halves | Top and bottom halves slide in and lock together. | `offset` |
| 26 | `write_on` | Write On | A stroke traces glyph outlines before filling them in. | `stroke_width` |
| 27 | `box_flick` | Box Flick with Text | A colored box sweeps in, reveals the text, and flicks away. | `box_color` |
| 28 | `viral_mix` | Viral Kinetic Mix | Stacked editorial lockups with mixed typography, emphasis, and word-synced blur entrance. | `preset`, `accent_color`, `contrast`, `blur_in`, `glow`, `tightness` |
| 29 | `karaoke_pop` | Karaoke Pop | Instant pill highlight and punch on the active spoken word in real time. | `pill_color`, `active_color`, `pop_scale`, `upcoming_alpha` |
| 30 | `editorial_serif_mix` | Editorial Serif Mix | Pairs clean sans-serif with italic serif on accented words, with a soft glow or editorial pill. | `accent_mode`, `accent_color`, `serif_scale`, `glow`, `blur_in`, `spread` |
| 31 | `selection_box` | Selection Box | Italic serif accent word framed by a design-tool selection box with 4 corner handles. | `box_color`, `border_width`, `handle_size`, `fill_alpha`, `spread` |
| 32 | `torn_paper` | Torn Paper | Cutout editorial paper strip with torn edges, subtle tilt, and crimson accent word. | `paper_color`, `accent_color`, `tilt_deg`, `jagged`, `pad_x` |
| 33 | `spotlight_sweep` | Spotlight Sweep | Pendular light beam sweeps across the title revealing metallic sheen and an optional luminous kicker strip. | `kicker_color`, `beam_width`, `ambient`, `cycles` |
| 34 | `stacked_echo` | Stacked Echo | Giant vibrant hero word in the background while the rest of the phrase overlays crisply in front. | `hero_color`, `hero_scale`, `overlap`, `hero_glow`, `hero_font` |
| 35 | `duo_invert` | Duo Invert | High-contrast kinetic typography that flips background/text polarity on every spoken word. | `dark_color`, `light_color`, `plate_mode`, `blur_snap`, `pad` |
| 36 | `corner_crosshair` | Corner Crosshair | Lime-yellow highlighter strip sweeping behind text, framed by 4 registration crosshairs (`+`) at the corners. | `highlight_color`, `crosshair_color`, `crosshair_size`, `pad_x`, `pad_y` |
| 37 | `numbered_badge` | Numbered Badge | Dark pill or chapter card with a numbered badge (`01`, `02`...) and automatic highlighting on `[variables]`. | `badge_num`, `badge_style`, `accent_color`, `pill_color` |
| 38 | `dark_pill_caption` | Dark Pill Caption | Compact translucent dark pill caption with dynamic highlight on the active spoken word (solid box or active color). | `active_mode`, `accent_color`, `pill_color`, `radius` |
| 39 | `curved_arc` | Curved Arc | Elegant circular-arc title with tangent per-letter rotation and optional cinema-style top pill. | `curvature`, `pill_border`, `blur_in` |
| 40 | `split_tier_headline` | Split Tier Headline | 3-tier viral lockup: subtle opener, giant glowing central keyword, and compact closer. | `accent_color`, `hero_scale`, `glow`, `blur_in` |
| 41 | `saas_rack_focus` | SaaS Rack Focus | SaaS-product-style entrance with progressive word-by-word rack focus, color accent, and optional frosted card. | `accent_color`, `max_blur`, `spread`, `card_mode`, `card_color` |

## Text Conventions

- Line wrapping: automatic by `max_width_frac`, `max_lines` (1–3), `max_words_per_line`; explicit `\n` breaks are honored.
- If the chosen font lacks a character, the engine searches for an outline glyph in another available font. Characters without an outline font and bitmap-only color emojis emit a warning and block export so text is never silently dropped.
- Combining diacritics are normalized to composed form when available while preserving original text indices used by animations.
- Left-to-right scripts use run- and font-level shaping, including mark positioning in Devanagari. Optional Latin ligatures are disabled to preserve per-letter animations. RTL remains out of scope for v1.
- Font size scales down when needed to fit max width. If explicit line breaks or word counts make the constraints unsatisfiable, the panel warns the user and export asks to split the caption or adjust limits.
- `strike_replace`: `old text|new text`.
- `rotating_word`: `Sentence with [one|another|third] word`.
- `typewriter`: `cursor_blink` sets cursor blink rate in Hz; zero keeps the cursor solid.
- `number_count_up`: animates the first number found (supports `.`/`,` and `%`, `$`, `+`).

## Preview Cards and Discovery

- `cadence-cli previews` (or `cargo run --release -p captions-core --example previews`) generates `assets/previews/<id>.gif` (256×144, 20 fps, looping) with sample text; embedded into the binary via `include_bytes!`.
- To inspect all templates and parameter schemas in JSON: `cadence-cli templates --json` or the MCP tool `cadence_list_templates`.
