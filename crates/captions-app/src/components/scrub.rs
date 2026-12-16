use crate::theme::{font_caption, Theme};
use eframe::egui::{self, Pos2, Sense, Stroke, Vec2};
use captions_core::project::Language;

fn tooltip(ui: &egui::Ui, has_default: bool) -> &'static str {
    let lang = ui.ctx().data(|data| data.get_temp::<Language>(egui::Id::unique("cadence_ui_language"))).unwrap_or(Language::En);
    crate::i18n::tr(lang, if has_default {
        "Drag ← / → to adjust · Shift: fine · Double-click: reset"
    } else {
        "Drag ← / → to adjust · Shift: fine"
    })
}

// ============================================================================
// Scrubby Numeric Labels (drag left/right over label to adjust value)
// ============================================================================

/// Interactive field label: hover shows `↔` resize cursor, dragging left/right adjusts `value`
/// within `range` (hold Shift for 0.2× fine precision; double-click resets if `default` is given).
pub fn scrub_label_f32(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    speed: f32,
    default: Option<f32>,
) -> bool {
    let p = theme.palette;
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font_caption(), p.text_secondary);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + 4.0, (galley.size().y + 6.0).max(20.0)),
        Sense::click_and_drag(),
    );

    let mut changed = false;
    let active = resp.dragged();
    let hovered = resp.hovered();

    if hovered || active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    if active {
        let dx = ui.input(|i| i.pointer.delta().x);
        if dx.abs() > 0.0 {
            let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
            let next = (*value + dx * speed * fine).clamp(*range.start(), *range.end());
            if (next - *value).abs() > f32::EPSILON {
                *value = next;
                changed = true;
            }
        }
    } else if resp.double_clicked() {
        if let Some(def) = default {
            let next = def.clamp(*range.start(), *range.end());
            if (next - *value).abs() > f32::EPSILON {
                *value = next;
                changed = true;
            }
        }
    }

    let color = if active {
        p.accent
    } else if hovered {
        p.text_primary
    } else {
        p.text_secondary
    };
    ui.painter().galley(Pos2::new(rect.min.x, rect.center().y - galley.size().y * 0.5), galley, color);

    // Subtle dotted underline affordance on hover/drag
    if hovered || active {
        let y = rect.max.y - 2.0;
        ui.painter().line_segment(
            [Pos2::new(rect.min.x, y), Pos2::new(rect.max.x - 4.0, y)],
            Stroke::new(1.0, if active { p.accent } else { p.text_tertiary.gamma_multiply(0.7) }),
        );
    }

    if hovered && !active {
        resp.on_hover_text(tooltip(ui, default.is_some()));
    }

    changed
}

/// Interactive field label for integer values (`u8` / `u32` via `i64` accumulator in egui temp data).
pub fn scrub_label_int(
    ui: &mut egui::Ui,
    theme: &Theme,
    id_salt: impl egui::AsIdSalt,
    label: &str,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    pixels_per_step: f32,
    default: Option<i32>,
) -> bool {
    let p = theme.palette;
    let id = ui.make_persistent_id(("scrub_int", id_salt));
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font_caption(), p.text_secondary);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + 4.0, (galley.size().y + 6.0).max(20.0)),
        Sense::click_and_drag(),
    );

    let mut changed = false;
    let active = resp.dragged();
    let hovered = resp.hovered();

    if hovered || active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    if resp.drag_started() {
        ui.ctx().data_mut(|d| d.insert_temp(id, *value as f32));
    }
    if active {
        let dx = ui.input(|i| i.pointer.delta().x);
        if dx.abs() > 0.0 {
            let fine = if ui.input(|i| i.modifiers.shift) { 0.25 } else { 1.0 };
            let prev_f: f32 = ui.ctx().data(|d| d.get_temp(id).unwrap_or(*value as f32));
            let next_f = (prev_f + (dx / pixels_per_step.max(1.0)) * fine)
                .clamp(*range.start() as f32, *range.end() as f32);
            ui.ctx().data_mut(|d| d.insert_temp(id, next_f));
            let next_i = next_f.round() as i32;
            if next_i != *value {
                *value = next_i;
                changed = true;
            }
        }
    } else if resp.double_clicked() {
        if let Some(def) = default {
            let next = def.clamp(*range.start(), *range.end());
            if next != *value {
                *value = next;
                changed = true;
            }
        }
    }

    let color = if active {
        p.accent
    } else if hovered {
        p.text_primary
    } else {
        p.text_secondary
    };
    ui.painter().galley(Pos2::new(rect.min.x, rect.center().y - galley.size().y * 0.5), galley, color);

    if hovered || active {
        let y = rect.max.y - 2.0;
        ui.painter().line_segment(
            [Pos2::new(rect.min.x, y), Pos2::new(rect.max.x - 4.0, y)],
            Stroke::new(1.0, if active { p.accent } else { p.text_tertiary.gamma_multiply(0.7) }),
        );
    }

    if hovered && !active {
        resp.on_hover_text(tooltip(ui, default.is_some()));
    }

    changed
}
