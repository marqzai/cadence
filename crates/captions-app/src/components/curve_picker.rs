use crate::theme::{font_caption, Theme, SPACE_XS};
use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};

// ============================================================================
// Motion Curve Preset Gallery + Interactive Cubic-Bezier Editor
// ============================================================================

fn draw_curve_path(painter: &egui::Painter, box_rect: Rect, curve: &captions_core::style::MotionCurve, color: Color32, width: f32) {
    let steps = 28usize;
    let mut pts = Vec::with_capacity(steps + 1);
    let pad_y = box_rect.height() * 0.16;
    let plot_h = (box_rect.height() - pad_y * 2.0).max(6.0);
    let base_y = box_rect.max.y - pad_y;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let y = curve.eval(t).clamp(-0.45, 1.45);
        let px = box_rect.min.x + t * box_rect.width();
        let py = (base_y - y * plot_h).clamp(box_rect.min.y + 1.0, box_rect.max.y - 1.0);
        pts.push(Pos2::new(px, py));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(width, color)));
}

/// Visual 3x3 curve preset gallery (each with a live graphical curve illustration)
/// paired with an interactive cubic-bezier canvas and manual P1/P2 numeric controls.
pub fn curve_picker_widget(
    ui: &mut egui::Ui,
    theme: &Theme,
    curve: &mut captions_core::style::MotionCurve,
) -> bool {
    let p = theme.palette;
    let mut changed = false;
    let avail_w = ui.available_width().max(180.0);

    // 1. Visual Curve Preset Gallery (3 columns x 3 rows)
    let cols = 3usize;
    let gap = 6.0;
    let cell_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(54.0);
    let cell_h = 52.0;

    egui::Grid::new("curve_presets_gallery")
        .num_columns(cols)
        .spacing([gap, gap])
        .show(ui, |ui| {
            for (idx, (label, preset)) in captions_core::style::MotionCurve::PRESETS.iter().enumerate() {
                let is_active = (curve.p1[0] - preset.p1[0]).abs() < 0.02
                    && (curve.p1[1] - preset.p1[1]).abs() < 0.02
                    && (curve.p2[0] - preset.p2[0]).abs() < 0.02
                    && (curve.p2[1] - preset.p2[1]).abs() < 0.02;

                let (rect, resp) = ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::click());
                let r = CornerRadius::same(10);
                let fill = if is_active {
                    p.accent.gamma_multiply(0.18)
                } else if resp.hovered() {
                    if p.is_dark { Color32::from_rgba_unmultiplied(255, 255, 255, 18) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 12) }
                } else if p.is_dark {
                    Color32::from_rgba_unmultiplied(15, 17, 24, 155)
                } else {
                    Color32::from_rgba_unmultiplied(245, 247, 251, 210)
                };
                let stroke = if is_active {
                    Stroke::new(1.3, p.accent)
                } else {
                    Stroke::new(1.0, p.border_subtle)
                };
                ui.painter().rect_filled(rect, r, fill);
                ui.painter().rect_stroke(rect, r, stroke, egui::StrokeKind::Inside);

                let plot_rect = Rect::from_min_max(
                    Pos2::new(rect.min.x + 8.0, rect.min.y + 5.0),
                    Pos2::new(rect.max.x - 8.0, rect.max.y - 17.0),
                );
                // Subtle baseline guide
                ui.painter().line_segment(
                    [Pos2::new(plot_rect.min.x, plot_rect.max.y - 3.0), Pos2::new(plot_rect.max.x, plot_rect.min.y + 3.0)],
                    Stroke::new(0.75, p.hairline),
                );
                draw_curve_path(
                    ui.painter(),
                    plot_rect,
                    preset,
                    if is_active { p.accent } else { p.text_primary.gamma_multiply(0.85) },
                    if is_active { 2.0 } else { 1.5 },
                );

                ui.painter().text(
                    Pos2::new(rect.center().x, rect.max.y - 8.0),
                    Align2::CENTER_CENTER,
                    *label,
                    font_caption(),
                    if is_active { p.accent } else { p.text_secondary },
                );

                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    *curve = *preset;
                    changed = true;
                }
                if (idx + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });

    ui.add_space(SPACE_XS);

    // 2. Interactive Cubic-Bezier Custom Curve Canvas (smooth drag + Shift fine precision)
    let canvas_h = 148.0;
    let (canvas_rect, canvas_resp) = ui.allocate_exact_size(Vec2::new(avail_w, canvas_h), Sense::click_and_drag());
    let bg = if p.is_dark {
        Color32::from_rgba_unmultiplied(12, 14, 20, 175)
    } else {
        Color32::from_rgba_unmultiplied(244, 246, 250, 225)
    };
    ui.painter().rect_filled(canvas_rect, CornerRadius::same(12), bg);
    ui.painter().rect_stroke(canvas_rect, CornerRadius::same(12), Stroke::new(1.0, p.border_subtle), egui::StrokeKind::Inside);

    let pad_x = 18.0;
    let pad_y = 26.0;
    let inner = Rect::from_min_max(
        Pos2::new(canvas_rect.min.x + pad_x, canvas_rect.min.y + pad_y),
        Pos2::new(canvas_rect.max.x - pad_x, canvas_rect.max.y - pad_y),
    );
    let to_screen = |nx: f32, ny: f32| {
        Pos2::new(
            inner.min.x + nx * inner.width(),
            inner.max.y - ny * inner.height(),
        )
    };
    let from_screen = |pos: Pos2| {
        (
            ((pos.x - inner.min.x) / inner.width().max(1.0)).clamp(0.0, 1.0),
            ((inner.max.y - pos.y) / inner.height().max(1.0)).clamp(-0.6, 1.6),
        )
    };

    // Grid lines
    for i in 0..=4 {
        let f = i as f32 / 4.0;
        let x = inner.min.x + f * inner.width();
        let y = inner.min.y + f * inner.height();
        ui.painter().line_segment([Pos2::new(x, inner.min.y), Pos2::new(x, inner.max.y)], Stroke::new(0.75, p.hairline));
        ui.painter().line_segment([Pos2::new(inner.min.x, y), Pos2::new(inner.max.x, y)], Stroke::new(0.75, p.hairline));
    }

    let p0_s = to_screen(0.0, 0.0);
    let p3_s = to_screen(1.0, 1.0);
    let p1_s = to_screen(curve.p1[0], curve.p1[1]);
    let p2_s = to_screen(curve.p2[0], curve.p2[1]);

    // Store raw `u8` (1 = P1, 2 = P2) — never Option<u8> — so get_temp::<u8> matches across frames!
    let drag_id = ui.make_persistent_id("curve_drag_handle_u8");
    let mut active_handle: Option<u8> = ui.ctx().data(|d| d.get_temp::<u8>(drag_id));

    if canvas_resp.double_clicked() {
        *curve = captions_core::style::MotionCurve::PRESETS[1].1; // Ease Out
        changed = true;
    } else if canvas_resp.drag_started_by(egui::PointerButton::Primary) {
        if let Some(pos) = canvas_resp.interact_pointer_pos() {
            let d1 = pos.distance(p1_s);
            let d2 = pos.distance(p2_s);
            let chosen: u8 = if d1 <= d2 { 1 } else { 2 };
            active_handle = Some(chosen);
            ui.ctx().data_mut(|d| d.insert_temp::<u8>(drag_id, chosen));
        }
    }

    if canvas_resp.dragged_by(egui::PointerButton::Primary) {
        let chosen = active_handle.unwrap_or_else(|| {
            if let Some(pos) = canvas_resp.interact_pointer_pos() {
                let c = if pos.distance(p1_s) <= pos.distance(p2_s) { 1 } else { 2 };
                ui.ctx().data_mut(|d| d.insert_temp::<u8>(drag_id, c));
                c
            } else {
                1
            }
        });
        active_handle = Some(chosen);
        let fine = ui.input(|i| i.modifiers.shift);
        if fine {
            // Shift held: 5x ultra-fine relative delta adjustment
            let delta = canvas_resp.drag_delta();
            let dx = (delta.x / inner.width().max(1.0)) * 0.20;
            let dy = (-delta.y / inner.height().max(1.0)) * 0.20;
            if chosen == 1 {
                curve.p1[0] = (curve.p1[0] + dx).clamp(0.0, 1.0);
                curve.p1[1] = (curve.p1[1] + dy).clamp(-0.6, 1.6);
            } else {
                curve.p2[0] = (curve.p2[0] + dx).clamp(0.0, 1.0);
                curve.p2[1] = (curve.p2[1] + dy).clamp(-0.6, 1.6);
            }
            changed = true;
        } else if let Some(pos) = canvas_resp.interact_pointer_pos() {
            let (nx, ny) = from_screen(pos);
            if chosen == 1 {
                curve.p1 = [nx, ny];
            } else {
                curve.p2 = [nx, ny];
            }
            changed = true;
        }
    }

    if canvas_resp.drag_stopped() {
        active_handle = None;
        ui.ctx().data_mut(|d| d.remove::<u8>(drag_id));
    }

    if canvas_resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if canvas_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    let p1_s = to_screen(curve.p1[0], curve.p1[1]);
    let p2_s = to_screen(curve.p2[0], curve.p2[1]);

    // Tangent arms
    ui.painter().line_segment([p0_s, p1_s], Stroke::new(1.3, p.accent.gamma_multiply(0.75)));
    ui.painter().line_segment([p3_s, p2_s], Stroke::new(1.3, p.accent_rose.gamma_multiply(0.75)));

    // Main cubic-bezier curve
    let steps = 44usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let y = curve.eval(t);
        pts.push(to_screen(t, y));
    }
    ui.painter().with_clip_rect(canvas_rect).add(egui::Shape::line(pts, Stroke::new(2.2, p.text_primary)));

    // Endpoint anchors & draggable P1/P2 circles (with active ring feedback)
    ui.painter().circle_filled(p0_s, 3.0, p.text_tertiary);
    ui.painter().circle_filled(p3_s, 3.0, p.text_tertiary);
    if active_handle == Some(1) {
        ui.painter().circle_filled(p1_s, 10.5, p.accent.gamma_multiply(0.28));
    }
    ui.painter().circle_filled(p1_s, 6.0, p.accent);
    ui.painter().circle_stroke(p1_s, 6.0, Stroke::new(1.5, Color32::WHITE));
    if active_handle == Some(2) {
        ui.painter().circle_filled(p2_s, 10.5, p.accent_rose.gamma_multiply(0.28));
    }
    ui.painter().circle_filled(p2_s, 6.0, p.accent_rose);
    ui.painter().circle_stroke(p2_s, 6.0, Stroke::new(1.5, Color32::WHITE));

    ui.add_space(4.0);

    // 3. Fine-precision numeric P1/P2 inputs (0.001 step + manual typing; Shift on graph = 5x fine)
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        ui.label(egui::RichText::new("P1").font(font_caption()).color(p.accent));
        changed |= ui.add(egui::DragValue::new(&mut curve.p1[0]).range(0.0..=1.0).speed(0.002).max_decimals(3)).changed();
        changed |= ui.add(egui::DragValue::new(&mut curve.p1[1]).range(-0.6..=1.6).speed(0.002).max_decimals(3)).changed();
        ui.add_space(4.0);
        ui.label(egui::RichText::new("P2").font(font_caption()).color(p.accent_rose));
        changed |= ui.add(egui::DragValue::new(&mut curve.p2[0]).range(0.0..=1.0).speed(0.002).max_decimals(3)).changed();
        changed |= ui.add(egui::DragValue::new(&mut curve.p2[1]).range(-0.6..=1.6).speed(0.002).max_decimals(3)).changed();
    });
    ui.label(
        egui::RichText::new("Drag P1/P2 on the graph · Shift = fine adjust · Double-click = reset")
            .font(font_caption())
            .color(p.text_tertiary),
    );

    changed
}
