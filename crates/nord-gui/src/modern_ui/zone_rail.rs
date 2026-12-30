//! Zone rail above the footer keybed: one block per keyboard zone of the program's split, with
//! each boundary at the left edge of the split key below (manual p.15, p.39).
//!
//! Spec: `docs/specs/morph-and-zones.md` section 2. The split key is the first key of the zone
//! above it (`zone_table`: a point's upper bound is its key - 1).

use super::keybed_geometry::{KeyGeometry, KeyView};
use super::state::ModernUiState;
use super::theme::{self, accent_morph, accent_organ, accent_piano, accent_synth};
use super::zones::{LayerKb, Section};
use crate::panel::bay_program::split::{note_name, SplitUi};
use crate::panel::Stage4PanelState;
use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use nord_core::engine::{zone_code, zone_leds_for, zone_table};

/// Height of the rail in points.
const HEIGHT: f32 = 13.0;

/// One keyboard zone of the split program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Zone {
    /// KB ZONE LEDs it covers (bit `u` = LED `u + 1`): an inactive point joins its neighbours.
    leds: u8,
    /// First key: the split key below it, `None` for the bottom zone.
    from: Option<u8>,
    /// Split key above it (first key of the next zone), `None` for the top zone.
    to: Option<u8>,
}

impl Zone {
    /// Whether any key of the zone is in `view`.
    fn visible(&self, view: KeyView) -> bool {
        self.from.is_none_or(|k| k <= view.high())
            && self.to.is_none_or(|k| k > view.low())
            && self.from.zip(self.to).is_none_or(|(a, b)| a < b)
    }
}

/// Keys of the Low / Mid / High points as the firmware routing plays them (nearest of the 11
/// positions, limited by the neighbouring points), `None` for an inactive point.
fn split_keys(on: bool, split: &SplitUi) -> [Option<u8>; 3] {
    let active = split.enabled.map(|e| on && e);
    let pos = split.notes.map(zone_table::split_setting_of);
    std::array::from_fn(|k| {
        active[k].then(|| {
            let setting = zone_table::split_index(active, pos, k);
            zone_table::SPLIT_NOTES[usize::from(setting)]
        })
    })
}

/// The zones the active points cut the keyboard into: one more than there are active points.
fn zones(keys: [Option<u8>; 3]) -> Vec<Zone> {
    let mut out = Vec::with_capacity(4);
    let (mut leds, mut from) = (0u8, None);
    for led in 0..4usize {
        leds |= 1 << led;
        // Points stored out of order can resolve to keys out of order: the rail never runs
        // backwards, the zone between them is empty. ASSUMED (display only; programs written by
        // the instrument keep the points in order).
        let to = keys
            .get(led)
            .copied()
            .flatten()
            .map(|k| k.max(from.unwrap_or(0)));
        if to.is_some() || led == 3 {
            out.push(Zone { leds, from, to });
            (leds, from) = (0, to);
        }
    }
    out
}

/// Whether a layer of `section` plays in the zone with `leds`, under the active points.
fn section_plays(kb: &LayerKb, section: Section, leds: u8, active: [bool; 3]) -> bool {
    let first = section.first_layer();
    (first..first + section.layers()).any(|slot| {
        let set = kb.zones_of(slot);
        let lit = zone_code(set).map_or(set, |code| zone_leds_for(code, active));
        lit & leds != 0
    })
}

/// Sections switched on: organ, piano, synth.
fn sections_on(state: &Stage4PanelState) -> [bool; 3] {
    [
        state.organ_a_active || state.organ_b_active,
        state.piano_a_active || state.piano_b_active,
        state.synth_a_active || state.synth_b_active || state.synth_c_active,
    ]
}

fn zone_color(org: bool, pno: bool, syn: bool) -> Color32 {
    match (pno, syn, org) {
        (true, false, true) | (false, true, true) => accent_morph(),
        (true, _, _) => accent_piano(),
        (false, true, false) => accent_synth(),
        (false, false, true) => accent_organ(),
        (false, false, false) => theme::border_strong(),
    }
}

const INK: Color32 = Color32::from_rgb(9, 11, 16);

/// Draws the first of `labels` that fits in `r`, if any.
fn label(p: &egui::Painter, r: Rect, labels: &[String]) {
    for text in labels {
        let galley = p.layout_no_wrap(text.clone(), FontId::proportional(8.0), INK);
        if galley.size().x + 4.0 <= r.width() {
            p.galley(r.center() - galley.size() * 0.5, galley, INK);
            return;
        }
    }
}

/// Renders the rail over a keybed of the same `width` and `view` placed below it.
pub(super) fn render_zone_rail(
    ui: &mut Ui,
    state: &Stage4PanelState,
    modern: &ModernUiState,
    width: f32,
    view: KeyView,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::hover());
    let p = ui.painter();
    let [org_on, pno_on, syn_on] = sections_on(state);
    let split = &state.program_ui.split;
    let keys = split_keys(state.split_active, split);

    if keys == [None; 3] {
        let parts: Vec<&str> = [(org_on, "ORGAN"), (pno_on, "PIANO"), (syn_on, "SYNTH")]
            .iter()
            .filter_map(|&(on, name)| on.then_some(name))
            .collect();
        let lbl = if parts.is_empty() {
            "FULL KEYBED · NO ACTIVE LAYERS".to_string()
        } else {
            format!("FULL KEYBED · {}", parts.join(" + "))
        };
        let col = if pno_on {
            accent_piano()
        } else if org_on {
            accent_organ()
        } else if syn_on {
            accent_synth()
        } else {
            theme::border_strong()
        };
        p.rect_filled(rect, crate::modern_ui::theme::corner(2), col);
        label(p, rect, &[lbl]);
        return;
    }

    let geo = KeyGeometry::new(rect.left(), rect.width(), view);
    let active = keys.map(|k| k.is_some());
    let zones = zones(keys);
    let shown: Vec<usize> = (0..zones.len())
        .filter(|&i| zones[i].visible(view))
        .collect();
    // Split keys beyond the keybed, named at the end of the rail they are off.
    let below: Vec<String> = keys
        .iter()
        .flatten()
        .filter(|&&k| k <= view.low())
        .map(|&k| note_name(k))
        .collect();
    let above: Vec<String> = keys
        .iter()
        .flatten()
        .filter(|&&k| k > view.high())
        .map(|&k| note_name(k))
        .collect();

    for &i in &shown {
        let zone = zones[i];
        let x0 = zone.from.map_or(rect.left(), |k| geo.key_left(k));
        let x1 = zone.to.map_or(rect.right(), |k| geo.key_left(k));
        let r = Rect::from_x_y_ranges(x0..=x1, rect.y_range());
        let org = org_on && section_plays(&modern.kb, Section::Organ, zone.leds, active);
        let pno = pno_on && section_plays(&modern.kb, Section::Piano, zone.leds, active);
        let syn = syn_on && section_plays(&modern.kb, Section::Synth, zone.leds, active);
        p.rect_filled(
            r,
            crate::modern_ui::theme::corner(2),
            zone_color(org, pno, syn),
        );

        let parts: Vec<&str> = [(pno, "PNO"), (syn, "SYN"), (org, "ORG")]
            .iter()
            .filter_map(|&(on, name)| on.then_some(name))
            .collect();
        let short = format!("Z{}", i + 1);
        let mut full = if parts.is_empty() {
            format!("{short} · OFF")
        } else {
            format!("{short} · {}", parts.join("+"))
        };
        if shown.first() == Some(&i) && !below.is_empty() {
            full = format!("‹ {}   {full}", below.join(" "));
        }
        if shown.last() == Some(&i) && !above.is_empty() {
            full = format!("{full}   {} ›", above.join(" "));
        }
        label(p, r, &[full, short]);
    }

    // The active points and the boundaries of the zones come in the same order.
    let points = (0..3).filter(|&k| active[k]);
    for (k, key) in points.zip(zones.iter().filter_map(|z| z.to)) {
        if key <= view.low() || key > view.high() {
            continue;
        }
        // The crossfade spans its half width in keys each side of the split key: a cross.
        let setting = match split.xfade[k] {
            nord_core::morph::CrossfadeWidth::Off => 0,
            nord_core::morph::CrossfadeWidth::Small => 1,
            nord_core::morph::CrossfadeWidth::Large => 2,
        };
        let half = zone_table::FADE_KEYS[setting];
        if half > 0 {
            let x0 = geo.key_left(key.saturating_sub(half));
            let x1 = geo.key_left(key + half);
            let line = Stroke::new(1.0_f32, Color32::from_black_alpha(150));
            let (top, bottom) = (rect.top() + 1.0, rect.bottom() - 1.0);
            p.line_segment([Pos2::new(x0, top), Pos2::new(x1, bottom)], line);
            p.line_segment([Pos2::new(x0, bottom), Pos2::new(x1, top)], line);
        }
        let x = geo.key_left(key);
        p.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(1.5_f32, INK),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::keybed_geometry::{C2_TO_C6, MIN_WHITE_W};
    use super::*;
    use nord_core::morph::CrossfadeWidth;

    fn split(enabled: [bool; 3], notes: [u8; 3]) -> SplitUi {
        SplitUi {
            enabled,
            notes,
            ..SplitUi::default()
        }
    }

    /// Paints the rail 290 points wide (10 per white key) and returns the x ranges of its blocks,
    /// the x of its boundary lines and its texts, all relative to the rail's left edge.
    fn paint(
        state: &Stage4PanelState,
        modern: &ModernUiState,
    ) -> (Vec<(f32, f32)>, Vec<f32>, Vec<String>) {
        let ctx = egui::Context::default();
        let mut left = 0.0;
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                left = ui.cursor().left();
                render_zone_rail(ui, state, modern, 290.0, C2_TO_C6);
            });
        });
        let round = |x: f32| ((x - left) * 10.0).round() / 10.0;
        let (mut blocks, mut lines, mut texts) = (Vec::new(), Vec::new(), Vec::new());
        for s in &out.shapes {
            match &s.shape {
                egui::Shape::Rect(r) if r.rect.height() == HEIGHT => {
                    blocks.push((round(r.rect.left()), round(r.rect.right())));
                }
                egui::Shape::LineSegment { points, stroke } if stroke.width == 1.5 => {
                    lines.push(round(points[0].x));
                }
                egui::Shape::Text(t) => texts.push(t.galley.text().to_string()),
                _ => {}
            }
        }
        (blocks, lines, texts)
    }

    fn split_state(enabled: [bool; 3], notes: [u8; 3]) -> Stage4PanelState {
        let mut state = Stage4PanelState {
            split_active: true,
            ..Default::default()
        };
        state.program_ui.split = split(enabled, notes);
        state
    }

    #[test]
    fn boundaries_sit_on_the_left_edge_of_the_split_keys() {
        let modern = ModernUiState::new(true);
        for (enabled, notes, edges) in [
            ([false, true, false], [48, 60, 72], vec![140.0]),
            ([true, false, true], [41, 60, 77], vec![30.0, 240.0]),
            ([true; 3], [48, 65, 72], vec![70.0, 170.0, 210.0]),
        ] {
            let (blocks, lines, _) = paint(&split_state(enabled, notes), &modern);
            assert_eq!(lines, edges, "{notes:?}");
            let mut xs = vec![0.0];
            xs.extend(&edges);
            xs.push(290.0);
            let want: Vec<(f32, f32)> = xs.windows(2).map(|w| (w[0], w[1])).collect();
            assert_eq!(blocks, want, "{notes:?}");
        }
    }

    #[test]
    fn no_active_point_draws_the_full_keybed() {
        let modern = ModernUiState::new(true);
        let mut off = split_state([true; 3], [48, 60, 72]);
        off.split_active = false;
        for state in [off, split_state([false; 3], [48, 60, 72])] {
            let (blocks, lines, texts) = paint(&state, &modern);
            assert_eq!(blocks, [(0.0, 290.0)]);
            assert!(lines.is_empty());
            assert!(texts[0].starts_with("FULL KEYBED"), "{texts:?}");
        }
    }

    #[test]
    fn points_beyond_the_keybed_are_named_at_the_ends_instead_of_drawn() {
        let modern = ModernUiState::new(true);
        // C2 is the first key of the keybed, C7 is above the last one.
        let (blocks, lines, texts) = paint(&split_state([true; 3], [36, 60, 96]), &modern);
        assert_eq!(blocks, [(0.0, 140.0), (140.0, 290.0)]);
        assert_eq!(lines, [140.0]);
        assert!(texts[0].starts_with("‹ C2   Z2"), "{texts:?}");
        assert!(texts[1].ends_with("C7 ›"), "{texts:?}");
    }

    #[test]
    fn an_inactive_point_joins_the_led_zones_beside_it() {
        let z = zones([None, Some(60), None]);
        assert_eq!(
            z.iter().map(|z| z.leds).collect::<Vec<_>>(),
            [0b0011, 0b1100]
        );
        assert_eq!(zones([Some(48), Some(60), Some(72)]).len(), 4);
        // Zone 1 alone with only the Mid point is the whole lower half, as the firmware table has it.
        let mut kb = LayerKb::default();
        kb.load_zones([0b0001, 0b0001, 0, 0, 0, 0, 0]);
        let mid = [false, true, false];
        assert!(section_plays(&kb, Section::Organ, 0b0011, mid));
        assert!(!section_plays(&kb, Section::Organ, 0b1100, mid));
    }

    #[test]
    fn keys_are_the_positions_the_engine_plays() {
        let all = [true; 3];
        assert_eq!(
            split_keys(true, &split(all, [42, 61, 127])),
            [Some(41), Some(60), Some(96)],
            "nearest of the 11 positions"
        );
        assert_eq!(
            split_keys(true, &split(all, [65, 48, 72])),
            [Some(41), Some(72), Some(72)],
            "points out of order are limited by their neighbours, as the engine does"
        );
        let crossed = zones([Some(60), Some(48), None]);
        assert_eq!((crossed[1].from, crossed[1].to), (Some(60), Some(60)));
        assert!(!crossed[1].visible(C2_TO_C6), "an empty zone is not drawn");
        assert_eq!(split_keys(false, &split(all, [48, 60, 72])), [None; 3]);
    }

    #[test]
    fn crossfade_crosses_span_the_fade_keys() {
        let modern = ModernUiState::new(true);
        let mut state = split_state([false, true, false], [48, 60, 72]);
        state.program_ui.split.xfade[1] = CrossfadeWidth::Small;
        let ctx = egui::Context::default();
        let mut left = 0.0;
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                left = ui.cursor().left();
                render_zone_rail(ui, &state, &modern, 290.0, C2_TO_C6);
            });
        });
        let cross: Vec<(f32, f32)> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::LineSegment { points, stroke } if stroke.width == 1.0 => {
                    Some(((points[0].x - left).round(), (points[1].x - left).round()))
                }
                _ => None,
            })
            .collect();
        // Six keys each side of C4: F#3 (straddling F3 / G3) to F#4.
        let g = KeyGeometry::new(0.0, 290.0, C2_TO_C6);
        let want = (g.key_left(54).round(), g.key_left(66).round());
        assert_eq!(cross, [want, want]);
    }

    #[test]
    fn the_rail_follows_the_view() {
        let modern = ModernUiState::new(true);
        let state = split_state([false, true, false], [48, 60, 72]);
        let at = |view: KeyView| {
            let ctx = egui::Context::default();
            let mut x = None;
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let left = ui.cursor().left();
                    render_zone_rail(ui, &state, &modern, 520.0, view);
                    x = Some(left);
                });
            });
            out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::LineSegment { points, stroke } if stroke.width == 1.5 => {
                    Some((points[0].x - x?).round())
                }
                _ => None,
            })
        };
        // C4 is the 24th white key of 52, ten points each; an octave up it is seven keys left.
        assert_eq!(at(KeyView::fit(52.0 * MIN_WHITE_W, 0)), Some(230.0));
        assert_eq!(at(KeyView::fit(52.0 * MIN_WHITE_W, 1)), Some(160.0));
    }
}
