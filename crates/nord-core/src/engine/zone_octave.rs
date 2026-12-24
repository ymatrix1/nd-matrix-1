//! Firmware limit of the organ and piano Octave Shift by the layer's key zone
//! (`--organ-octave-limit`, `--piano-octave-limit`).
//!
//! VERIFIED: `0xC01B0F6C` clamps a layer's stored shift to `-((lower - 9) / 12) ..= (120 - upper) /
//! 12`, where `lower` and `upper` are the zone's keys ([`super::zone_table`]); without a split that
//! is -1..+1. The organ (class 0) and piano (class 1) stores get the same limits. Checked by
//! `tools/arm_octave_limit.py --check` (0 mismatches over every split state) and [`digest`].
//! Evidence: `docs/research/organ-octave-limit.md`.

use super::zone_table::{self, ZoneRange};
use super::*;

/// Lowest and highest octave shift an organ or piano layer plays in `range`.
pub fn octave_limits(range: ZoneRange) -> (i8, i8) {
    let lo = -((i32::from(range.lower.0) - 9) / 12);
    let hi = (120 - i32::from(range.upper.0)) / 12;
    (lo as i8, hi as i8)
}

/// FNV-1a 64 stream pinned against `tools/arm_octave_limit.py` `digest()`.
pub fn digest() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut eat = |v: i8| h = (h ^ u64::from(v as i32 as u32)).wrapping_mul(0x0100_0000_01B3);
    for m in 0..8usize {
        let flags = [m & 1 != 0, m & 2 != 0, m & 4 != 0];
        for code in 0..12u8 {
            for a in 0..11u8 {
                for b in 0..11u8 {
                    for c in 0..11u8 {
                        let (lo, hi) = octave_limits(zone_table::zone_range(
                            code,
                            flags,
                            [a, b, c],
                            [0; 3],
                            0,
                        ));
                        eat(lo);
                        eat(hi);
                    }
                }
            }
        }
    }
    h
}

impl Stage4Engine {
    /// Gives the organ and piano layers the shift limits of their current zones, or none for a
    /// section whose switch is off. Allocation free; runs for every render chunk and before an
    /// organ or piano note starts.
    pub(super) fn apply_zone_octave_limits(&mut self) {
        let [oa, ob, pa, pb] = [
            (LayerId::OrganA, self.organ_octave_limit),
            (LayerId::OrganB, self.organ_octave_limit),
            (LayerId::PianoA, self.piano_octave_limit),
            (LayerId::PianoB, self.piano_octave_limit),
        ]
        .map(|(layer, on)| {
            on.then(|| octave_limits(self.routing.zone_range(layer, &self.split_router.splits)))
        });
        self.organ_a.zone_octave_limit = oa.unwrap_or(crate::organ::NO_ZONE_OCTAVE_LIMIT);
        self.organ_b.zone_octave_limit = ob.unwrap_or(crate::organ::NO_ZONE_OCTAVE_LIMIT);
        self.piano_a.zone_octave_limit = pa;
        self.piano_b.zone_octave_limit = pb;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_opts::FirmwareOptions;

    #[test]
    fn digest_matches_the_arm_checked_python_model() {
        // `python tools/arm_octave_limit.py` prints the same value after `--check` found 0 mismatches.
        assert_eq!(digest(), 0x2D94_1720_E3F8_65DB);
    }

    #[test]
    fn the_limits_follow_the_zone_keys() {
        let limits = |lower, upper| {
            octave_limits(ZoneRange {
                lower: (lower, 0),
                upper: (upper, 0),
            })
        };
        assert_eq!(limits(21, 108), (-1, 1), "no split");
        assert_eq!(limits(21, 59), (-1, 5), "below a middle split");
        assert_eq!(limits(60, 108), (-4, 1), "above it");
    }

    /// Organ A below a middle split and Organ B above it, both stored two octaves up.
    fn split_organs(limit: bool) -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        FirmwareOptions {
            organ_octave_limit: limit,
            ..FirmwareOptions::default()
        }
        .apply_exact(&mut e);
        e.routing.kb_zone[..2].copy_from_slice(&[0, 6]);
        e.routing.split_active = [false, true, false];
        e.split_router.splits[1].midi_note = 60;
        e.organ_a.octave_shift = 2;
        e.organ_b.octave_shift = 2;
        e
    }

    #[test]
    fn each_organ_layer_takes_the_limit_of_its_own_zone() {
        let mut e = split_organs(true);
        e.apply_zone_octave_limits();
        assert_eq!((e.organ_a.octave_steps(), e.organ_b.octave_steps()), (2, 1));
        assert_eq!(e.organ_b.octave_shift, 2, "the stored shift is kept");
        let mut off = split_organs(false);
        off.apply_zone_octave_limits();
        assert_eq!(off.organ_b.octave_steps(), 2);
    }

    /// The limited layer renders what the same layer with the smaller stored shift renders, from
    /// the first note on (before any block has run) and after a block.
    #[test]
    fn a_note_above_the_split_sounds_one_octave_down_from_the_stored_two() {
        let render = |mut e: Stage4Engine| -> Vec<[f32; 2]> {
            e.scene.scene_1_mask = 1 << LayerId::OrganB as u8;
            e.handle_midi(MidiEvent::NoteOn {
                channel: 0,
                note: 72,
                velocity: 100,
            });
            let (mut l, mut r) = ([0.0f32; 2048], [0.0f32; 2048]);
            e.process_block(&mut l, &mut r);
            l.iter().zip(r).map(|(&l, r)| [l, r]).collect()
        };
        let limited = render(split_organs(true));
        let mut one = split_organs(false);
        one.organ_b.octave_shift = 1;
        let mut two = split_organs(false);
        two.organ_b.octave_shift = 2;
        assert_eq!(limited, render(one));
        assert_ne!(limited, render(two));
    }

    /// The GUI and the plugin render through `render_frames`, which has no `begin_block`.
    #[test]
    fn a_split_edit_reaches_the_layer_on_the_next_render_without_a_new_note() {
        let mut e = split_organs(true);
        e.render_frames(64, |_, _| {});
        assert_eq!(e.organ_b.octave_steps(), 1);
        e.routing.split_active = [false; 3];
        e.routing.kb_zone[..2].copy_from_slice(&[0, 0]);
        e.split_router.splits[1].midi_note = 72;
        e.routing.split_active = [false, true, false];
        e.render_frames(64, |_, _| {});
        // Organ B now sits below a split at C5: the stored two octaves are allowed
        assert_eq!(e.organ_b.octave_steps(), 2);
    }

    /// Piano A below a middle split and Piano B above it, both stored two octaves up.
    fn split_pianos(limit: bool) -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        FirmwareOptions {
            piano_octave_limit: limit,
            ..FirmwareOptions::default()
        }
        .apply_exact(&mut e);
        e.routing.kb_zone[2..4].copy_from_slice(&[0, 6]);
        e.routing.split_active = [false, true, false];
        e.split_router.splits[1].midi_note = 60;
        e.piano_a.octave_shift = 2;
        e.piano_b.octave_shift = 2;
        e
    }

    #[test]
    fn a_piano_note_above_the_split_sounds_one_octave_down_from_the_stored_two() {
        let render = |mut e: Stage4Engine| -> Vec<[f32; 2]> {
            e.scene.scene_1_mask = 1 << LayerId::PianoB as u8;
            e.handle_midi(MidiEvent::NoteOn {
                channel: 0,
                note: 72,
                velocity: 100,
            });
            (0..2048).map(|_| e.render_frame()).collect()
        };
        let limited = render(split_pianos(true));
        let stored = |shift| {
            let mut e = split_pianos(false);
            e.piano_b.octave_shift = shift;
            render(e)
        };
        assert!(limited.iter().any(|f| f[0] != 0.0));
        assert_eq!(limited, stored(1));
        assert_ne!(limited, stored(2));
        let mut e = split_pianos(true);
        e.organ_octave_limit = false;
        e.render_frames(64, |_, _| {});
        assert_eq!((e.piano_a.octave_steps(), e.piano_b.octave_steps()), (2, 1));
        assert_eq!(e.piano_b.octave_shift, 2, "the stored shift is kept");
        assert_eq!(e.organ_b.zone_octave_limit, (-2, 2), "its own switch");
    }

    #[test]
    fn both_limits_are_on_by_default_and_each_opt_out_is_its_own() {
        let parse = |a: &[&str]| {
            let a: Vec<String> = a.iter().map(|s| (*s).to_string()).collect();
            FirmwareOptions::from_args_with_env(&a, None).unwrap()
        };
        let o = parse(&["--legacy-organ-octave-limit"]);
        assert!(!o.organ_octave_limit && o.piano_octave_limit);
        let o = parse(&["--legacy-piano-octave-limit"]);
        assert!(o.organ_octave_limit && !o.piano_octave_limit);
        for o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            assert!(o.organ_octave_limit && o.piano_octave_limit);
        }
        let o = FirmwareOptions::legacy_all();
        assert!(!o.organ_octave_limit && !o.piano_octave_limit);
    }
}
