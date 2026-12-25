//! Paints the Synth OLED: bezel, header, graphic area and the three soft labels above the dials.

use super::graphics::{paint_graphic, FG};
use super::oled_view::view_of;
use crate::panel::prelude::*;
use crate::panel::ui_state::SynthUi;
use egui::FontId;

/// Draw the ARM-verified Synth OLED directly inside an arbitrary `disp` rect (used by `baked_view`),
/// scaling typography and row heights proportionally so header, graphic, and soft tabs never overlap.
pub(crate) fn paint_oled_in_rect(
    p: &Painter,
    disp: Rect,
    sui: &mut SynthUi,
    sample: Option<&str>,
    hint: Option<&str>,
) {
    let dial_xs = [
        disp.left() + disp.width() * 0.17,
        disp.left() + disp.width() * 0.50,
        disp.left() + disp.width() * 0.83,
    ];
    p.rect_filled(disp.expand(1.5), 2.5, Color32::from_rgb(10, 11, 13));
    p.rect_filled(disp, 2.0, OLED_BG);
    let p = p.with_clip_rect(disp);
    let v = view_of(sui, sample);
    // With the firmware fonts loaded the waveform page is laid out on the real 128 x 64 grid.
    if super::oled_fw::paint(&p, disp, &v, hint.unwrap_or(v.title)) {
        return;
    }
    let font_px = disp.height() * 0.14;
    let tab_font_px = font_px * 0.92;
    let k = font_px / 8.5;
    let header_h = font_px + 2.5 * k;
    let soft_h = (font_px * 2.35 + 4.0 * k).min(disp.height() * 0.42);

    let title_clip = Rect::from_min_max(
        disp.min,
        pos2(disp.right() - font_px * 1.4, disp.top() + header_h),
    );
    p.with_clip_rect(title_clip.intersect(disp)).text(
        disp.left_top() + vec2(3.0, 1.5) * k,
        Align2::LEFT_TOP,
        hint.unwrap_or(v.title),
        FontId::monospace(font_px),
        FG,
    );
    p.text(
        pos2(disp.right() - 3.0 * k, disp.top() + 1.5 * k),
        Align2::RIGHT_TOP,
        v.layer.to_string(),
        FontId::monospace(font_px),
        FG,
    );
    let sep_y = disp.top() + header_h;
    p.line_segment(
        [
            pos2(disp.left() + 2.0, sep_y),
            pos2(disp.right() - 2.0, sep_y),
        ],
        Stroke::new(0.8_f32, FG.gamma_multiply(0.6)),
    );
    let area = Rect::from_min_max(
        pos2(disp.left() + 2.0, sep_y + 1.5),
        pos2(
            disp.right() - 2.0,
            (disp.bottom() - soft_h).max(sep_y + 4.0),
        ),
    );
    paint_graphic(&p.with_clip_rect(area), area, &v.graphic, k);

    let val_y = disp.bottom() - soft_h + k;
    let tab_h = tab_font_px + 2.5 * k;
    let tab_cy = disp.bottom() - tab_h * 0.5 - 1.5 * k;
    for (i, s) in v.soft.iter().enumerate() {
        let Some(s) = s else { continue };
        let x = dial_xs[i];
        let col = if s.dim { FG.gamma_multiply(0.4) } else { FG };
        let val_w = p
            .layout_no_wrap(s.value.clone(), FontId::monospace(tab_font_px), col)
            .rect
            .width();
        p.text(
            pos2(soft_x(disp, x, val_w), val_y),
            Align2::CENTER_TOP,
            &s.value,
            FontId::monospace(tab_font_px),
            col,
        );
        let tab_col = col.gamma_multiply(0.85);
        let w = p
            .layout_no_wrap(s.label.to_string(), FontId::monospace(tab_font_px), tab_col)
            .rect
            .width();
        let cx = soft_x(disp, x, w);
        let tab = Rect::from_center_size(pos2(cx, tab_cy), vec2(w + 3.5, tab_h));
        p.rect_filled(tab, 1.0, tab_col);
        p.text(
            tab.center(),
            Align2::CENTER_CENTER,
            s.label,
            FontId::monospace(tab_font_px),
            OLED_BG,
        );
    }
}

/// Centre x for text of width `w` wanted at `x`, shifted so it stays inside the glass.
fn soft_x(disp: Rect, x: f32, w: f32) -> f32 {
    let half = w * 0.5 + 1.0;
    x.clamp(
        disp.left() + half,
        (disp.right() - half).max(disp.left() + half),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::support::shapes_painted;
    use crate::panel::ui_state::SynthPage;

    #[test]
    fn soft_text_is_pulled_inside_the_glass() {
        let disp = Rect::from_min_size(pos2(100.0, 100.0), vec2(60.0, 40.0));
        // A dial at the glass edge: a 27 px wide name must not stick out.
        assert!((soft_x(disp, 100.0, 27.0) - 114.5).abs() < 1e-3);
        assert!((soft_x(disp, 170.0, 27.0) - 145.5).abs() < 1e-3);
        assert_eq!(soft_x(disp, 130.0, 27.0), 130.0);
    }

    #[test]
    fn oled_paints_every_page() {
        let mut sui = SynthUi::new();
        for page in [
            SynthPage::Waveform,
            SynthPage::FilterType,
            SynthPage::EnvOsc,
            SynthPage::EnvFilter,
            SynthPage::EnvAmp,
            SynthPage::LfoWave,
            SynthPage::Arp(1),
            SynthPage::Arp(3),
            SynthPage::Vibrato,
            SynthPage::PitchSmp,
            SynthPage::Extern,
        ] {
            sui.page = page;
            let n = shapes_painted(|_ui, p, rect, _s, _a| {
                paint_oled_in_rect(p, rect, &mut sui, None, None)
            });
            assert!(n >= 5, "{page:?} painted {n} shapes");
        }
    }
}
