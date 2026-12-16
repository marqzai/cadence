use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke};

// ============================================================================
// Procedural Vector Icons (crisp geometric strokes on normalized 16x16 grid)
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Play,
    Pause,
    Reset,
    Refresh,
    Search,
    StarFilled,
    StarOutline,
    Plus,
    Trash,
    Copy,
    Download,
    Upload,
    Folder,
    Save,
    Undo,
    Redo,
    Sliders,
    Sparkles,
    Sun,
    Moon,
    Check,
    Alert,
    Close,
    Minimize,
    Maximize,
    Restore,
    ChevronDown,
    Link,
    External,
    Terminal,
    Help,
}

pub fn paint_icon(painter: &egui::Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    let s = size * 0.5;
    let stroke = Stroke::new((size * 0.115).clamp(1.25, 2.0), color);
    let pt = |x: f32, y: f32| Pos2::new(center.x + x * s, center.y + y * s);

    match icon {
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![pt(-0.45, -0.62), pt(0.65, 0.0), pt(-0.45, 0.62)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            let r = CornerRadius::same(1);
            painter.rect_filled(Rect::from_min_max(pt(-0.52, -0.6), pt(-0.14, 0.6)), r, color);
            painter.rect_filled(Rect::from_min_max(pt(0.14, -0.6), pt(0.52, 0.6)), r, color);
        }
        Icon::Reset => {
            painter.line_segment([pt(-0.52, -0.55), pt(-0.52, 0.55)], stroke);
            painter.add(egui::Shape::convex_polygon(
                vec![pt(0.52, -0.55), pt(-0.28, 0.0), pt(0.52, 0.55)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Refresh => {
            let steps = 16;
            let start = -std::f32::consts::FRAC_PI_4;
            let sweep = std::f32::consts::PI * 1.55;
            let r = 0.62;
            let mut arc = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let a = start - sweep * (i as f32 / steps as f32);
                arc.push(pt(a.cos() * r, a.sin() * r));
            }
            painter.add(egui::Shape::line(arc, stroke));
            // Arrowhead at the clockwise end of the arc (top-right)
            let tip = pt(start.cos() * r, start.sin() * r);
            painter.line_segment([tip, pt(0.55, -0.78)], stroke);
            painter.line_segment([tip, pt(0.10, -0.44)], stroke);
        }
        Icon::Search => {
            painter.circle_stroke(pt(-0.12, -0.12), s * 0.52, stroke);
            painter.line_segment([pt(0.28, 0.28), pt(0.72, 0.72)], stroke);
        }
        Icon::StarFilled | Icon::StarOutline => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 0.82 } else { 0.36 };
                pts.push(pt(angle.cos() * r, angle.sin() * r));
            }
            if matches!(icon, Icon::StarFilled) {
                for i in 0..10 {
                    let next = (i + 1) % 10;
                    painter.add(egui::Shape::convex_polygon(vec![center, pts[i], pts[next]], color, Stroke::NONE));
                }
            } else {
                pts.push(pts[0]);
                painter.add(egui::Shape::line(pts, stroke));
            }
        }
        Icon::Plus => {
            painter.line_segment([pt(0.0, -0.62), pt(0.0, 0.62)], stroke);
            painter.line_segment([pt(-0.62, 0.0), pt(0.62, 0.0)], stroke);
        }
        Icon::Trash => {
            painter.line_segment([pt(-0.65, -0.45), pt(0.65, -0.45)], stroke);
            painter.line_segment([pt(-0.25, -0.45), pt(-0.2, -0.7)], stroke);
            painter.line_segment([pt(0.25, -0.45), pt(0.2, -0.7)], stroke);
            painter.line_segment([pt(-0.2, -0.7), pt(0.2, -0.7)], stroke);
            painter.add(egui::Shape::line(
                vec![pt(-0.5, -0.45), pt(-0.42, 0.72), pt(0.42, 0.72), pt(0.5, -0.45)],
                stroke,
            ));
        }
        Icon::Copy => {
            let r = CornerRadius::same(2);
            painter.rect_stroke(Rect::from_min_max(pt(-0.2, -0.2), pt(0.68, 0.68)), r, stroke, egui::StrokeKind::Middle);
            painter.add(egui::Shape::line(
                vec![pt(-0.2, -0.68), pt(-0.68, -0.68), pt(-0.68, 0.2)],
                stroke,
            ));
        }
        Icon::Download => {
            painter.line_segment([pt(0.0, -0.68), pt(0.0, 0.32)], stroke);
            painter.add(egui::Shape::line(vec![pt(-0.42, -0.05), pt(0.0, 0.36), pt(0.42, -0.05)], stroke));
            painter.line_segment([pt(-0.62, 0.68), pt(0.62, 0.68)], stroke);
        }
        Icon::Upload => {
            painter.line_segment([pt(0.0, 0.36), pt(0.0, -0.64)], stroke);
            painter.add(egui::Shape::line(vec![pt(-0.42, -0.22), pt(0.0, -0.66), pt(0.42, -0.22)], stroke));
            painter.line_segment([pt(-0.62, 0.68), pt(0.62, 0.68)], stroke);
        }
        Icon::Folder => {
            painter.add(egui::Shape::line(
                vec![
                    pt(-0.72, -0.58),
                    pt(-0.15, -0.58),
                    pt(0.05, -0.35),
                    pt(0.72, -0.35),
                    pt(0.72, 0.58),
                    pt(-0.72, 0.58),
                    pt(-0.72, -0.58),
                ],
                stroke,
            ));
        }
        Icon::Save => {
            let r = CornerRadius::same(2);
            painter.rect_stroke(Rect::from_min_max(pt(-0.66, -0.66), pt(0.66, 0.66)), r, stroke, egui::StrokeKind::Middle);
            painter.rect_stroke(Rect::from_min_max(pt(-0.36, -0.66), pt(0.36, -0.15)), CornerRadius::ZERO, stroke, egui::StrokeKind::Middle);
            painter.rect_stroke(Rect::from_min_max(pt(-0.36, 0.12), pt(0.36, 0.66)), CornerRadius::ZERO, stroke, egui::StrokeKind::Middle);
        }
        Icon::Undo => {
            painter.add(egui::Shape::line(
                vec![pt(-0.58, -0.12), pt(0.18, -0.12), pt(0.52, 0.08), pt(0.52, 0.42), pt(0.18, 0.58), pt(-0.35, 0.58)],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![pt(-0.22, -0.52), pt(-0.62, -0.12), pt(-0.22, 0.28)],
                stroke,
            ));
        }
        Icon::Redo => {
            painter.add(egui::Shape::line(
                vec![pt(0.58, -0.12), pt(-0.18, -0.12), pt(-0.52, 0.08), pt(-0.52, 0.42), pt(-0.18, 0.58), pt(0.35, 0.58)],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![pt(0.22, -0.52), pt(0.62, -0.12), pt(0.22, 0.28)],
                stroke,
            ));
        }
        Icon::Sliders => {
            for (y, kx) in [(-0.48, -0.22), (0.0, 0.30), (0.48, -0.08)] {
                painter.line_segment([pt(-0.72, y), pt(0.72, y)], stroke);
                painter.circle_filled(pt(kx, y), s * 0.22, color);
            }
        }
        Icon::Sparkles => {
            painter.line_segment([pt(0.0, -0.78), pt(0.0, 0.78)], stroke);
            painter.line_segment([pt(-0.78, 0.0), pt(0.78, 0.0)], stroke);
            painter.circle_filled(pt(0.52, -0.52), s * 0.14, color);
        }
        Icon::Sun => {
            painter.circle_stroke(center, s * 0.38, stroke);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                painter.line_segment([pt(a.cos() * 0.58, a.sin() * 0.58), pt(a.cos() * 0.82, a.sin() * 0.82)], stroke);
            }
        }
        Icon::Moon => {
            let mut arc = Vec::new();
            for i in 0..=10 {
                let a = 0.55 + (i as f32 / 10.0) * 4.2;
                arc.push(pt(a.cos() * 0.65, a.sin() * 0.65));
            }
            painter.add(egui::Shape::line(arc, stroke));
        }
        Icon::Check => {
            painter.add(egui::Shape::line(vec![pt(-0.62, 0.05), pt(-0.15, 0.52), pt(0.68, -0.48)], stroke));
        }
        Icon::Alert => {
            painter.add(egui::Shape::line(
                vec![pt(0.0, -0.72), pt(0.74, 0.62), pt(-0.74, 0.62), pt(0.0, -0.72)],
                stroke,
            ));
            painter.line_segment([pt(0.0, -0.22), pt(0.0, 0.22)], stroke);
            painter.circle_filled(pt(0.0, 0.44), s * 0.09, color);
        }
        Icon::Close => {
            painter.line_segment([pt(-0.5, -0.5), pt(0.5, 0.5)], stroke);
            painter.line_segment([pt(0.5, -0.5), pt(-0.5, 0.5)], stroke);
        }
        Icon::Minimize => {
            painter.line_segment([pt(-0.52, 0.2), pt(0.52, 0.2)], stroke);
        }
        Icon::Maximize => {
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.5, -0.5), pt(0.5, 0.5)),
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Icon::Restore => {
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.56, -0.2), pt(0.26, 0.56)),
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.add(egui::Shape::line(
                vec![pt(-0.2, -0.2), pt(-0.2, -0.56), pt(0.56, -0.56), pt(0.56, 0.2), pt(0.26, 0.2)],
                stroke,
            ));
        }
        Icon::ChevronDown => {
            painter.add(egui::Shape::line(vec![pt(-0.48, -0.2), pt(0.0, 0.32), pt(0.48, -0.2)], stroke));
        }
        Icon::Link => {
            painter.line_segment([pt(-0.25, 0.25), pt(0.25, -0.25)], stroke);
            painter.circle_stroke(pt(-0.36, 0.36), s * 0.28, stroke);
            painter.circle_stroke(pt(0.36, -0.36), s * 0.28, stroke);
        }
        Icon::External => {
            painter.add(egui::Shape::line(vec![pt(0.05, -0.62), pt(0.66, -0.62), pt(0.66, -0.01)], stroke));
            painter.line_segment([pt(-0.1, 0.14), pt(0.64, -0.6)], stroke);
            painter.add(egui::Shape::line(
                vec![pt(-0.15, -0.45), pt(-0.64, -0.45), pt(-0.64, 0.64), pt(0.45, 0.64), pt(0.45, 0.15)],
                stroke,
            ));
        }
        Icon::Terminal => {
            painter.add(egui::Shape::line(vec![pt(-0.58, -0.38), pt(-0.15, 0.0), pt(-0.58, 0.38)], stroke));
            painter.line_segment([pt(0.05, 0.38), pt(0.62, 0.38)], stroke);
        }
        Icon::Help => {
            painter.circle_stroke(center, s * 0.80, stroke);
            painter.add(egui::Shape::line(
                vec![
                    pt(-0.24, -0.22),
                    pt(-0.18, -0.40),
                    pt(0.0, -0.46),
                    pt(0.20, -0.38),
                    pt(0.24, -0.18),
                    pt(0.10, -0.04),
                    pt(0.0, 0.04),
                    pt(0.0, 0.16),
                ],
                stroke,
            ));
            painter.circle_filled(pt(0.0, 0.42), (size * 0.08).clamp(1.0, 1.7), color);
        }
    }
}
