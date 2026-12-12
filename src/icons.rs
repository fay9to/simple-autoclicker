//! Small vector icons. Every icon is drawn with the same stroke weight so the
//! set reads as one hand.

use eframe::egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Play,
    Record,
    Stop,
    More,
    Pick,
    Sun,
    Moon,
    Globe,
    Minus,
    Close,
    ChevronLeft,
    Cursor,
    ArrowRight,
}

/// Draws one of the vector icons. `erase` is the colour behind the icon; it is
/// only used by the crescent moon, which is a circle with a bite taken out.
pub fn draw_icon(painter: &Painter, rect: Rect, kind: IconKind, color: Color32, erase: Color32) {
    let w = rect.width();
    let h = rect.height();
    let (l, t) = (rect.left(), rect.top());

    match kind {
        IconKind::Play => {
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(l + w * 0.18, t + h * 0.08),
                    Pos2::new(l + w * 0.92, t + h * 0.50),
                    Pos2::new(l + w * 0.18, t + h * 0.92),
                ],
                color,
                Stroke::NONE,
            ));
        }
        IconKind::Record => {
            painter.circle_filled(rect.center(), w * 0.46, color);
        }
        IconKind::Stop => {
            let s = w * 0.60;
            painter.rect_filled(
                Rect::from_center_size(rect.center(), Vec2::splat(s)),
                CornerRadius::same((s * 0.22).round() as u8),
                color,
            );
        }
        IconKind::More => {
            let d = w * 0.21;
            let gap = d * 0.6;
            let total = d * 3.0 + gap * 2.0;
            let mut x = rect.center().x - total * 0.5;
            let y = rect.center().y;
            for _ in 0..3 {
                painter.circle_filled(Pos2::new(x + d * 0.5, y), d * 0.5, color);
                x += d + gap;
            }
        }
        IconKind::Pick => {
            let stroke = Stroke::new((w * 0.15).max(1.5), color);
            let c = rect.center();
            let r = w * 0.28;
            painter.circle_stroke(c, r, stroke);
            painter.line_segment([Pos2::new(c.x, t), Pos2::new(c.x, t + h * 0.16)], stroke);
            painter.line_segment(
                [Pos2::new(c.x, rect.bottom() - h * 0.16), Pos2::new(c.x, rect.bottom())],
                stroke,
            );
            painter.line_segment([Pos2::new(l, c.y), Pos2::new(l + w * 0.16, c.y)], stroke);
            painter.line_segment(
                [Pos2::new(rect.right() - w * 0.16, c.y), Pos2::new(rect.right(), c.y)],
                stroke,
            );
            painter.circle_filled(c, (r * 0.22).max(1.0), color);
        }
        IconKind::Sun => {
            let size = w.min(h);
            let c = rect.center();
            let core = size * 0.22;
            painter.circle_filled(c, core, color);
            let stroke = Stroke::new((size * 0.09).max(1.4), color);
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::PI / 4.0;
                let r0 = core * 1.9;
                let r1 = size * 0.46;
                let dir = Vec2::new(angle.cos(), angle.sin());
                painter.line_segment([c + dir * r0, c + dir * r1], stroke);
            }
        }
        IconKind::Moon => {
            let size = w.min(h);
            painter.circle_filled(rect.center(), size * 0.48, color);
            painter.circle_filled(
                rect.center() + Vec2::new(size * 0.32, -size * 0.10),
                size * 0.41,
                erase,
            );
        }
        IconKind::Globe => {
            let c = rect.center();
            let r = w * 0.44;
            let stroke = Stroke::new((w * 0.10).max(1.2), color);
            painter.circle_stroke(c, r, stroke);
            painter.line_segment(
                [Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)],
                stroke,
            );
            let mut left = Vec::new();
            let mut right = Vec::new();
            for i in 0..=24 {
                let a = -std::f32::consts::FRAC_PI_2
                    + i as f32 * std::f32::consts::PI / 24.0;
                let dx = r * 0.52 * a.sin();
                let dy = r * a.cos();
                left.push(Pos2::new(c.x - dx.abs(), c.y + dy));
                right.push(Pos2::new(c.x + dx.abs(), c.y + dy));
            }
            painter.add(Shape::line(left, stroke));
            painter.add(Shape::line(right, stroke));
        }
        IconKind::Minus => {
            let stroke = Stroke::new((w * 0.11).max(1.5), color);
            painter.line_segment(
                [
                    Pos2::new(l + w * 0.18, rect.center().y),
                    Pos2::new(rect.right() - w * 0.18, rect.center().y),
                ],
                stroke,
            );
        }
        IconKind::Close => {
            let stroke = Stroke::new((w * 0.11).max(1.5), color);
            let m = w * 0.24;
            painter.line_segment(
                [
                    Pos2::new(l + m, t + m),
                    Pos2::new(rect.right() - m, rect.bottom() - m),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.right() - m, t + m),
                    Pos2::new(l + m, rect.bottom() - m),
                ],
                stroke,
            );
        }
        IconKind::ChevronLeft => {
            let stroke = Stroke::new((w * 0.12).max(1.6), color);
            let c = rect.center();
            painter.line_segment(
                [Pos2::new(c.x + w * 0.14, c.y - h * 0.24), Pos2::new(c.x - w * 0.14, c.y)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - w * 0.14, c.y), Pos2::new(c.x + w * 0.14, c.y + h * 0.24)],
                stroke,
            );
        }
        IconKind::Cursor => {
            let points = vec![
                Pos2::new(l + w * 0.28, t + h * 0.10),
                Pos2::new(l + w * 0.28, t + h * 0.86),
                Pos2::new(l + w * 0.44, t + h * 0.69),
                Pos2::new(l + w * 0.56, t + h * 0.95),
                Pos2::new(l + w * 0.69, t + h * 0.89),
                Pos2::new(l + w * 0.57, t + h * 0.64),
                Pos2::new(l + w * 0.77, t + h * 0.61),
            ];
            painter.add(eframe::egui::epaint::PathShape {
                points,
                closed: true,
                fill: color,
                stroke: Default::default(),
            });
        }
        IconKind::ArrowRight => {
            let stroke = Stroke::new((w * 0.11).max(1.5), color);
            let m = w * 0.16;
            painter.line_segment(
                [
                    Pos2::new(l + m, rect.center().y),
                    Pos2::new(rect.right() - m, rect.center().y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.right() - m - w * 0.26, rect.center().y - h * 0.24),
                    Pos2::new(rect.right() - m, rect.center().y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.right() - m, rect.center().y),
                    Pos2::new(rect.right() - m - w * 0.26, rect.center().y + h * 0.24),
                ],
                stroke,
            );
        }
    }
}
