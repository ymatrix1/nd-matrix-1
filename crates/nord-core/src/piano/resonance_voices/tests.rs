use super::super::npno_level::{set_res_facts, test_image, NpnoLevel};
use super::super::touch_curve::TouchCurve;
use super::super::PianoTimbre;
use super::tables::{Partial, ResonanceTables, INTERVALS};
use super::*;

const TOP: u8 = 89;

/// Synthetic tables: the octave below the struck key is partial 0, the octave above partial 1.
pub(super) fn tables() -> Arc<ResonanceTables> {
    let mut intervals = [(1000, 0, 0); INTERVALS];
    intervals[0] = (-12, 0, 4 << 21);
    intervals[1] = (12, 1, 2 << 21);
    let mut partials = [Partial::default(); PARTIALS];
    partials[0] = Partial {
        semitones: 0,
        cents: 0,
        struck_ms: 1,
        held_ms: 1,
    };
    partials[1] = Partial {
        semitones: 12,
        cents: 0,
        struck_ms: 1,
        held_ms: 1,
    };
    Arc::new(ResonanceTables {
        intervals,
        partials,
    })
}

pub(super) fn layer(level_db: i8) -> PianoLayer {
    layer_of_class(level_db, 0)
}

fn layer_of_class(level_db: i8, class: u8) -> PianoLayer {
    let mut image = test_image(60, &[(0, 0, 0), (0, 10, 0)], 0);
    set_res_facts(&mut image, TOP, level_db);
    image[0x44] = class;
    let mut sound = NpnoSound::new_synthetic("g", 60, &[0.2; 48_000], 48_000.0);
    let stroke = sound.strokes[0].clone();
    sound.strokes = vec![stroke; 2];
    sound.firmware_level = NpnoLevel::parse(&image).map(Arc::new);
    let mut layer = PianoLayer::new(48_000.0);
    layer.set_sound(Some(Arc::new(sound)));
    layer.string_resonance_enabled = true;
    layer.resonance_tables = Some(tables());
    layer.resonance_tables_tried = true;
    layer.firmware_resonance_voices = true;
    layer
}

/// `(sounding key, partial)` of the live resonance voices that are not releasing.
pub(super) fn voices(layer: &PianoLayer) -> Vec<(u8, Option<u8>)> {
    let mut out: Vec<_> = layer
        .voices
        .iter()
        .filter(|v| v.active && !v.releasing)
        .filter_map(|v| v.resonance.map(|r| (v.sounding_key, r.partial)))
        .collect();
    out.sort_unstable();
    out
}

#[test]
fn every_held_key_and_each_reinforced_partial_start_a_voice() {
    let mut p = layer(0);
    p.note_on(48, 90);
    assert_eq!(voices(&p), vec![], "nothing else is held");
    p.note_on(60, 100);
    assert_eq!(voices(&p), vec![(48, None), (60, Some(0))]);
    p.note_on(49, 100);
    // 49 reinforces nothing: the two other keys are held, so each gets its own voice.
    assert_eq!(voices(&p), vec![(48, None), (60, None), (60, Some(0))]);
}

#[test]
fn nothing_starts_with_the_switch_off_string_res_off_or_the_pedal_down() {
    for case in 0..3 {
        let mut p = layer(0);
        match case {
            0 => p.firmware_resonance_voices = false,
            1 => p.string_resonance_enabled = false,
            _ => p.set_damper_pedal(true, 127), // built at the lift, `lift.rs`
        }
        p.note_on(48, 90);
        p.note_on(60, 100);
        assert_eq!(voices(&p), vec![], "case {case}");
    }
}

#[test]
fn a_held_key_above_both_the_struck_key_and_key_64_has_no_voice_of_its_own() {
    for (held, struck, own) in [(63, 62, true), (64, 63, false), (67, 68, true)] {
        let mut p = layer(0);
        p.note_on(held, 90);
        p.note_on(struck, 100);
        let got = voices(&p).iter().any(|&(_, partial)| partial.is_none());
        assert_eq!(got, own, "held {held} struck {struck}");
    }
    // The partial of the struck key does not depend on it.
    let mut p = layer(0);
    p.note_on(76, 90);
    p.note_on(64, 100);
    assert_eq!(voices(&p), vec![(76, Some(1))]);
}

#[test]
fn keys_without_a_damper_get_no_voice() {
    let mut p = layer(0);
    p.note_on(TOP, 90);
    p.note_on(TOP - 12, 100);
    assert_eq!(voices(&p), vec![]);
}

#[test]
fn gains_rise_to_the_firmware_values() {
    let mut p = layer(-6);
    p.note_on(48, 90);
    p.note_on(60, 100);
    for _ in 0..96 {
        p.render_frame();
    }
    let gain = |partial: Option<u8>| {
        p.voices
            .iter()
            .find(|v| v.active && v.resonance.is_some_and(|r| r.partial == partial))
            .map(|v| v.gain)
            .unwrap()
    };
    let v = f32::from(timbre_gain::internal_velocity(100) >> 3) / 127.0;
    // The ARM gains over the 0.25 it gives a struck note's own voice.
    assert!((gain(None) - v * v).abs() < 1e-6);
    // weight 1.0, key 48 is -3 dB, the file -6 dB, one key in the sum.
    let want = 3.0 / 4.0 * 10.0f32.powf(-9.0 / 20.0);
    assert!((gain(Some(0)) - want).abs() < 1e-5, "{}", gain(Some(0)));
}

#[test]
fn the_menu_level_and_the_soft_timbre_move_only_the_partial_voices() {
    let strike = |class: u8, timbre: PianoTimbre, menu_db: f32| {
        let mut p = layer_of_class(0, class);
        p.timbre = timbre;
        p.string_res_gain = 10.0f32.powf(menu_db / 20.0);
        p.note_on(48, 90);
        p.note_on(60, 100);
        gains(&mut p)
    };
    let (held, partial) = strike(5, PianoTimbre::Off, 0.0);
    for (got, db) in [
        (strike(5, PianoTimbre::Off, 6.0), 6.0f32),
        (strike(5, PianoTimbre::Off, -6.0), -6.0),
        (strike(5, PianoTimbre::Soft, 0.0), -3.0),
        (strike(6, PianoTimbre::Soft, 6.0), 3.0),
        (strike(5, PianoTimbre::Mid, 0.0), 0.0),
        (strike(2, PianoTimbre::Soft, 0.0), 0.0),
    ] {
        assert_eq!(got.0, held, "{db}");
        let want = partial * 10.0f32.powf(db / 20.0);
        assert!((got.1 - want).abs() < 1e-6, "{db}: {} {want}", got.1);
    }
}

/// The risen gains of the held key's voice and of the partial voice.
pub(super) fn gains(p: &mut PianoLayer) -> (f32, f32) {
    for _ in 0..96 {
        p.render_frame();
    }
    let gain = |partial: Option<u8>| {
        p.voices
            .iter()
            .find(|v| v.active && v.resonance.is_some_and(|r| r.partial == partial))
            .map(|v| v.gain)
            .unwrap()
    };
    (gain(None), gain(Some(0)))
}

#[test]
fn the_zone_gain_of_each_key_scales_its_voices() {
    let mut plain = layer(0);
    plain.note_on(48, 90);
    plain.note_on(60, 100);
    let (held, partial) = gains(&mut plain);
    let mut zoned = layer(0);
    zoned.note_on_with_gain(48, 90, 0.5);
    zoned.note_on_with_gain(60, 100, 0.25);
    let (held_zoned, partial_zoned) = gains(&mut zoned);
    assert!((held_zoned - 0.5 * held).abs() < 1e-6);
    assert!((partial_zoned - 0.25 * partial).abs() < 1e-6);
}

#[test]
fn the_soft_pedal_lowers_the_velocity_of_the_voices_too() {
    let mut p = layer(0);
    p.firmware_soft_pedal = true;
    p.set_soft_pedal(true, 127);
    p.note_on(48, 90);
    p.note_on(60, 100);
    let soft = super::super::soft_pedal::effective_velocity(100);
    assert!(soft < 100);
    let v = f32::from(timbre_gain::internal_velocity(soft) >> 3) / 127.0;
    assert!((gains(&mut p).0 - v * v).abs() < 1e-6);
}

#[test]
fn a_held_keys_release_ends_its_voices_and_the_struck_release_does_not() {
    let mut p = layer(0);
    p.note_on(48, 90);
    p.note_on(60, 100);
    p.note_off(60);
    assert_eq!(voices(&p), vec![(48, None), (60, Some(0))]);
    p.note_off(48);
    assert_eq!(voices(&p), vec![]);
    // Under the pedal the voices wait for it.
    let mut p = layer(0);
    p.note_on(48, 90);
    p.note_on(60, 100);
    p.set_damper_pedal(true, 127);
    p.note_off(48);
    assert_eq!(voices(&p).len(), 2);
    p.set_damper_pedal(false, 0);
    assert_eq!(voices(&p), vec![]);
}

#[test]
fn a_restrike_replaces_the_voices() {
    let mut p = layer(0);
    p.note_on(48, 90);
    p.note_on(60, 100);
    p.note_on(60, 100);
    assert_eq!(voices(&p), vec![(48, None), (60, Some(0))]);
}

/// VERIFIED: the start levels of the ARM run on Velvet Grand (held key 48, struck key 60 at
/// velocities 30 to 127). Returns early without the factory backup (D20).
#[test]
fn velvet_grand_levels_equal_the_arm() {
    let path = std::env::var_os("NS4_FACTORY_BACKUP")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
        });
    if !path.is_file() {
        nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
        return;
    }
    let archive = crate::cbin::Ns4BackupArchive::open(&path).unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let bytes = archive
        .read_entry(&mut file, "Piano/Grand/Velvet Grand Med 6.1.npno")
        .unwrap();
    let model = NpnoLevel::parse(&bytes).unwrap();
    assert_eq!(model.first_undamped_key(), 89);
    assert_eq!(model.res_level_db(), 0);
    let q23 = |key, position: u16| {
        model
            .resonance_stroke(key, position, position as i16)
            .unwrap()
            .1 as i64
    };
    assert!((q23(48, HELD_POSITION) - 85_482).abs() <= 1);
    for (velocity, want) in [
        (30, 205_674),
        (64, 518_266),
        (100, 1_012_857),
        (127, 1_367_712),
    ] {
        let t = u16::from(TouchCurve::Medium.velocity_position(velocity));
        let got = q23(60, struck_position(t));
        assert!((got - want).abs() <= 1, "velocity {velocity}: {got}");
    }
    // The partial voice of the runs at a pedal lift: stroke level and rate word.
    let (_, level, rate_word) = model.resonance_stroke(72, 93, 93).unwrap();
    assert!((i64::from(level) - 912_838).abs() <= 1, "{level}");
    assert_eq!(rate_word, 0x7F_FF8B);
}
