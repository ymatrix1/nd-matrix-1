//! Renders one gallery state and writes down what it painted.

use super::entries::Draw;
use egui::{Color32, Pos2, Rect, Shape, Vec2};
use std::fmt::Write;

fn flatten(shape: Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(v) => v.into_iter().for_each(|s| flatten(s, out)),
        Shape::Noop => {}
        s => out.push(s),
    }
}

/// The rectangle the component took and the shapes it painted, in a dark 240 pt wide window.
pub(super) fn painted(draw: &Draw) -> (Rect, Vec<Shape>) {
    let ctx = egui::Context::default();
    crate::modern_ui::theme::apply_modern_visuals_mode(&ctx, false);
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, 200.0))),
        ..Default::default()
    };
    let mut rect = Rect::NOTHING;
    let mut marks = (0, 0);
    let mut shapes = Vec::new();
    // The first frame loads fonts and textures; the second is the picture.
    for _ in 0..2 {
        let out = ctx.run(input.clone(), |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.inner_margin(8))
                .show(ctx, |ui| {
                    let layer = ui.layer_id();
                    let next =
                        |ui: &egui::Ui| ui.ctx().graphics(|g| g.get(layer).map(|l| l.next_idx()));
                    marks.0 = next(ui).map_or(0, |i| i.0);
                    rect = ui.scope(|ui| draw(ui)).response.rect;
                    marks.1 = next(ui).map_or(0, |i| i.0);
                });
        });
        shapes.clear();
        for clipped in out.shapes.into_iter().skip(marks.0).take(marks.1 - marks.0) {
            flatten(clipped.shape, &mut shapes);
        }
    }
    (rect, shapes)
}

fn half(v: f32) -> f32 {
    (v * 2.0).round() / 2.0 + 0.0
}

fn rect_text(r: Rect) -> String {
    format!(
        "{},{} {}x{}",
        half(r.min.x),
        half(r.min.y),
        half(r.width()),
        half(r.height())
    )
}

fn color(c: Color32) -> String {
    format!("{:02x}{:02x}{:02x}{:02x}", c.r(), c.g(), c.b(), c.a())
}

pub(super) fn describe(state: &str, rect: Rect, shapes: &[Shape]) -> String {
    let mut out = format!("# {state} [{}]\n", rect_text(rect));
    for s in shapes {
        let what = match s {
            Shape::Rect(r) => format!(
                "rect fill={} stroke={} {}",
                color(r.fill),
                r.stroke.width,
                color(r.stroke.color)
            ),
            Shape::Circle(c) => format!(
                "circle fill={} stroke={} {}",
                color(c.fill),
                c.stroke.width,
                color(c.stroke.color)
            ),
            Shape::Text(t) => {
                let section = t.galley.job.sections.first();
                format!(
                    "text {:?} size={} {}",
                    t.galley.text(),
                    section.map_or(0.0, |s| s.format.font_id.size),
                    color(section.map_or(t.fallback_color, |s| s.format.color))
                )
            }
            Shape::Path(p) => format!(
                "path points={} fill={} width={}",
                p.points.len(),
                color(p.fill),
                p.stroke.width
            ),
            Shape::LineSegment { stroke, .. } => {
                format!("line width={} {}", stroke.width, color(stroke.color))
            }
            Shape::Mesh(m) => format!("mesh vertices={}", m.vertices.len()),
            _ => "other".into(),
        };
        let _ = writeln!(out, "{what} [{}]", rect_text(s.visual_bounding_rect()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_are_written_to_half_a_point() {
        assert_eq!(half(1.26), 1.5);
        assert_eq!(half(-0.1), 0.0);
        assert_eq!(color(Color32::WHITE), "ffffffff");
    }
}
