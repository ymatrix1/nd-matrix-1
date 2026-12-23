//! Fixtures shared by the timbre filter tests (synthetic rows and sounds, no firmware data).

use std::sync::Arc;

use super::biquad::Biquad;
use super::table::{Words, MODES, SECTIONS};
use super::TimbreFilterTable;
use crate::piano::npno_level::{test_image, NpnoLevel};
use crate::piano::{NpnoSound, PianoLayer, PianoTimbre};

/// ASSUMED: synthetic test row, the identity section under the assumed word order (s7.2).
pub(super) const UNITY: Words = [1.0, 0.0, 0.0, 0.0, 0.0];

/// Mode 1 (Clav `kEq` 1): first order high pass; mode `0xC` (`kEq` 6): half gain; mode `0x10`
/// (generic Soft): quarter gain; mode `0x15` (Electric `kEq` 3): double gain; the others unity.
pub(super) fn synthetic() -> Arc<TimbreFilterTable> {
    let mut rows = [[UNITY; SECTIONS]; MODES];
    rows[0x1][0] = [1.0, -1.0, 0.9, 0.0, 0.0];
    rows[0xC][2] = [0.5, 0.0, 0.0, 0.0, 0.0];
    rows[0x10][1] = [0.25, 0.0, 0.0, 0.0, 0.0];
    rows[0x15][3] = [2.0, 0.0, 0.0, 0.0, 0.0];
    Arc::new(TimbreFilterTable { rows })
}

/// Opted-in layer with a synthetic sound of file class `class` and the synthetic table.
pub(super) fn layer(class: u8, timbre: PianoTimbre) -> PianoLayer {
    let mut image = test_image(60, &[(0, 40, 0)], 0);
    image[0x44] = class;
    let mut sound = NpnoSound::new_synthetic("fw", 60, &[0.2; 256], 48_000.0);
    sound.firmware_level = NpnoLevel::parse(&image).map(Arc::new);
    let mut layer = PianoLayer::new(48_000.0);
    layer.set_sound(Some(Arc::new(sound)));
    layer.timbre = timbre;
    layer.firmware_timbre_gain = true;
    layer.set_timbre_filter_table(Some(synthetic()));
    layer
}

pub(super) fn played(l: &mut PianoLayer) -> [f32; 2] {
    l.process_timbre(0.8, -0.4, 1.0 / 48_000.0)
}

/// `|H|` of a section at `w` radians per sample.
pub(super) fn magnitude(s: Biquad, w: f64) -> f64 {
    let at = |c0: f32, c1: f32, c2: f32| {
        let re = f64::from(c0) + f64::from(c1) * w.cos() + f64::from(c2) * (2.0 * w).cos();
        let im = -f64::from(c1) * w.sin() - f64::from(c2) * (2.0 * w).sin();
        re.hypot(im)
    };
    at(s.b0, s.b1, s.b2) / at(1.0, -s.a1, -s.a2)
}

#[test]
fn the_fixture_table_is_unity_except_the_named_rows() {
    let table = synthetic();
    let changed = table.rows.iter().flatten().filter(|&&w| w != UNITY).count();
    assert_eq!(changed, 4);
}
