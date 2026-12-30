//! Pitch stick bend range (PSTICK/RNG), per layer, in semitones.
//!
//! Manual OS v1.6x p.28: the Synth layers' bend range "can be set in semitone steps" by holding
//! PSTICK/RNG (Shift+Layer B) and picking a value from the displayed list. Organ (p.18) and Piano
//! (p.23) have no range list: PSTICK bends them "2 semitones up and down". Spec:
//! `docs/specs/midi-and-control.md` section 2a.

use super::*;

/// Default bend range of every layer.
/// VERIFIED (Piano): the ARM bends a piano voice by 2 semitones (`tools/arm_control_laws.py bend`,
/// `floor((value - 8192) * 200 / 8192)` cents). VERIFIED (Synth): the firmware default index 1 of
/// [`PSTICK_RANGE_LIST`] is `2 semi` (`arm-edit-params.csv`). EMPIRICAL (Organ): "2 semitones up
/// and down", manual p.18; no organ bend was run on the firmware.
pub const PSTICK_DEFAULT_RANGE: u8 = 2;
/// VERIFIED: the Pitch Stick Range choices in menu order, `Edt_Syn_kPitchStickRange` `0..=9`
/// (default index 1 = `2 semi`, matching the manual's "2 semitones"): the display strings
/// `1 semi` .. `-24 semi` are contiguous at `bank0_CODE.bin@0x2D3479`, the label `Pitch Stick
/// Range` follows at `0x2D34D8`, and the edit id range `0..9` (`docs/research/arm-edit-params.csv`)
/// has ten entries. Checked by `tests::range_list_has_the_ten_firmware_choices` and
/// `python tools/ns4_fw_choices.py target/fw_unpacked/bank0_CODE.bin`. The two negative entries
/// are not an inverted stick: they bend 2 semitones up and 12 or 24 down
/// (see [`synth_bend_semitones`]). The hardware cannot select 6, 8, 9 or 11 semitones (the panel
/// steps the list, `docs/research/assumed-constants-audit.md`).
pub const PSTICK_RANGE_LIST: [i8; 10] = [1, 2, 3, 4, 5, 7, 10, 12, -12, -24];
/// Smallest selectable range: one semitone.
/// VERIFIED: first entry of [`PSTICK_RANGE_LIST`].
/// Checked by `tests::range_list_is_the_firmware_string_list`.
pub const PSTICK_MIN_RANGE: u8 = 1;
/// Largest positive selectable range.
/// VERIFIED: last positive entry of [`PSTICK_RANGE_LIST`] (`12 semi`).
/// Checked by `tests::range_list_is_the_firmware_string_list`.
pub const PSTICK_MAX_RANGE: u8 = 12;

/// Bend in semitones of a Synth layer at stick position `norm` (`-1..=1`, `(value - 8192) / 8192`)
/// with the range entry `range`: `min(R, 2) |x| + max(R - 2, 0) x^2`, signed as the stick, where
/// `R` is the reach of that side. A positive entry reaches `range` both ways; `-12` and `-24`
/// reach 2 up and 12 or 24 down.
///
/// VERIFIED: the word the ARM writes to the layer's common block (`DM(0xE02E8 + 32 L)`, semitones
/// in Q8.24) for every entry, `tools/arm_pstick_synth.py`
/// (`docs/research/data/pstick-synth-bend.csv`), checked by
/// `the_synth_bend_law_equals_the_firmware_words`, max err 0.001 semitone. ASSUMED: the same law
/// for the positive values a host can write that are not in the list.
pub fn synth_bend_semitones(norm: f32, range: i8) -> f32 {
    let reach = if range < 0 && norm >= 0.0 {
        f32::from(PSTICK_DEFAULT_RANGE)
    } else {
        f32::from(range.unsigned_abs())
    };
    let x = norm.abs();
    let linear = f32::from(PSTICK_DEFAULT_RANGE);
    (reach.min(linear) * x + (reach - linear).max(0.0) * x * x).copysign(norm)
}

impl Stage4Engine {
    /// Switches the firmware bend law of the Synth layers on or off and re-derives the bend.
    pub fn set_synth_pstick_law(&mut self, on: bool) {
        self.synth_pstick_law = on;
        self.apply_bend();
    }

    /// Sets the bend range of `layer` to the entry of [`PSTICK_RANGE_LIST`] nearest to
    /// `semitones` (`-12` and `-24` extend the downward bend only; `0` is `1`) and re-derives
    /// the bend. Only Synth layers honour it ([`Self::pstick_range_semitones`]). Allocation-free.
    pub fn set_pstick_range(&mut self, layer: LayerId, semitones: i8) {
        self.pedals.pstick_range[layer as usize] = nearest_range(semitones);
        self.apply_bend();
    }

    /// Bend range in effect for `layer`: the PSTICK/RNG setting on Synth layers, a fixed
    /// [`PSTICK_DEFAULT_RANGE`] on Organ and Piano layers (no range list there, p.18, p.23).
    /// Negative for the two downward entries.
    pub fn pstick_range_semitones(&self, layer: LayerId) -> i8 {
        match layer {
            LayerId::SynthA | LayerId::SynthB | LayerId::SynthC => {
                let r = self.pedals.pstick_range[layer as usize];
                // The plugin writes any `1..=12` host value straight into the field (6, 8, 9 and
                // 11 included), so a positive value keeps its own pitch; only the setter snaps to
                // the firmware list.
                if r > 0 {
                    r.clamp(PSTICK_MIN_RANGE as i8, PSTICK_MAX_RANGE as i8)
                } else {
                    nearest_range(r)
                }
            }
            _ => PSTICK_DEFAULT_RANGE as i8,
        }
    }
}

/// The [`PSTICK_RANGE_LIST`] entry nearest to `semitones` (ties go to the smaller magnitude; the
/// two positive neighbours `12` and `-12` of `0` resolve to `1`).
fn nearest_range(semitones: i8) -> i8 {
    if semitones == 0 {
        return PSTICK_MIN_RANGE as i8;
    }
    PSTICK_RANGE_LIST
        .iter()
        .copied()
        .min_by_key(|&r| (i16::from(r) - i16::from(semitones)).abs() * 100 + i16::from(r.abs()))
        .unwrap_or(PSTICK_DEFAULT_RANGE as i8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bend_up(e: &mut Stage4Engine) {
        e.handle_midi(MidiEvent::PitchBend {
            channel: 0,
            value: 16383,
        });
    }

    #[test]
    fn range_list_has_the_ten_firmware_choices() {
        assert_eq!(PSTICK_RANGE_LIST.len(), 10, "edit id range 0..=9");
        assert_eq!(
            PSTICK_RANGE_LIST[1] as u8, PSTICK_DEFAULT_RANGE,
            "default index 1"
        );
        let row: Vec<&str> = include_str!("../../../../docs/research/arm-edit-params.csv")
            .lines()
            .map(|l| l.split(',').collect::<Vec<_>>())
            .find(|c| c.len() > 6 && c[3] == "Edt_Syn_kPitchStickRange")
            .expect("row");
        let default_index: usize = row[6].parse().unwrap();
        assert_eq!(
            PSTICK_RANGE_LIST[default_index] as u8, PSTICK_DEFAULT_RANGE,
            "firmware edit table default"
        );
        let positive: Vec<i8> = PSTICK_RANGE_LIST
            .iter()
            .copied()
            .filter(|r| *r > 0)
            .collect();
        assert_eq!(positive.first().copied(), Some(PSTICK_MIN_RANGE as i8));
        assert_eq!(positive.last().copied(), Some(PSTICK_MAX_RANGE as i8));
        assert!(positive.windows(2).all(|w| w[0] < w[1]), "ascending");
    }

    /// The `N semi` choice strings in front of the `Pitch Stick Range` label of the OS update
    /// file (`NS4_WAVE_TABLES`; skips without it), as `tools/ns4_fw_choices.py` reads them.
    #[test]
    fn range_list_is_the_firmware_string_list() {
        let Ok(path) = std::env::var(crate::render_opts_wave::WAVE_TABLES_ENV) else {
            nord_testskip::skip(
                "NS4_WAVE_TABLES unset: skipping a test that needs the OS update file",
            );
            return;
        };
        let code = crate::dsp_image::bank0_code(std::path::Path::new(path.trim())).unwrap();
        let label = b"Pitch Stick Range\0";
        let at = code.windows(label.len()).position(|w| w == label).unwrap();
        let choices: Vec<i8> = code[at - 0x90..at]
            .split(|&b| b == 0)
            .filter_map(|s| s.strip_suffix(b" semi"))
            .filter_map(|s| {
                let start = s
                    .iter()
                    .rposition(|b| !(b.is_ascii_digit() || *b == b'-'))
                    .map_or(0, |i| i + 1);
                std::str::from_utf8(&s[start..]).ok()?.parse().ok()
            })
            .collect();
        assert_eq!(choices, PSTICK_RANGE_LIST);
    }

    #[test]
    fn setter_snaps_to_the_firmware_list() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_pstick_range(LayerId::SynthA, 0);
        assert_eq!(e.pedals.pstick_range[4], 1);
        e.set_pstick_range(LayerId::SynthA, 127);
        assert_eq!(e.pedals.pstick_range[4], 12);
        e.set_pstick_range(LayerId::SynthA, 7);
        assert_eq!(e.pstick_range_semitones(LayerId::SynthA), 7);
        e.set_pstick_range(LayerId::SynthA, 6);
        assert_eq!(
            e.pstick_range_semitones(LayerId::SynthA),
            5,
            "the hardware has no 6; the nearer entry wins, a tie takes the smaller"
        );
        e.pedals.pstick_range[4] = 6;
        assert_eq!(
            e.pstick_range_semitones(LayerId::SynthA),
            6,
            "a host value written to the field keeps its pitch"
        );
        for &r in &PSTICK_RANGE_LIST {
            e.set_pstick_range(LayerId::SynthB, r);
            assert_eq!(e.pstick_range_semitones(LayerId::SynthB), r, "{r}");
        }
        e.set_pstick_range(LayerId::SynthB, -100);
        assert_eq!(e.pstick_range_semitones(LayerId::SynthB), -24);
    }

    #[test]
    fn the_synth_bend_law_equals_the_firmware_words() {
        let csv = include_str!("../../../../docs/research/data/pstick-synth-bend.csv");
        let mut n = 0;
        for line in csv.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            let index: usize = f[1].parse().unwrap();
            let value: f32 = f[2].parse().unwrap();
            let norm = (value - 8192.0) / 8192.0;
            let got = synth_bend_semitones(norm, PSTICK_RANGE_LIST[index]);
            if f[0] == "0" {
                assert!(
                    f[3].is_empty(),
                    "{line}: a layer with the stick off gets no word"
                );
            } else {
                let arm: f32 = f[3].parse().unwrap();
                assert!((got - arm).abs() < 0.001, "{line}: {got}");
                n += 1;
            }
        }
        assert!(n >= 80, "{n}");
    }

    #[test]
    fn the_downward_entries_keep_two_semitones_up() {
        let mut e = Stage4Engine::new(48_000.0);
        e.pedals.pstick[4] = true;
        for (range, down) in [(-12, -1200.0), (-24, -2400.0)] {
            e.set_pstick_range(LayerId::SynthA, range);
            bend_up(&mut e);
            assert!((e.synth_a.bend_cents - 200.0).abs() < 0.5);
            e.handle_midi(MidiEvent::PitchBend {
                channel: 0,
                value: 0,
            });
            assert!((e.synth_a.bend_cents - down).abs() < 0.5);
        }
    }

    #[test]
    fn a_wide_range_is_curved_and_the_opt_out_is_linear() {
        let mut e = Stage4Engine::new(48_000.0);
        e.pedals.pstick[4] = true;
        e.set_pstick_range(LayerId::SynthA, 12);
        e.handle_midi(MidiEvent::PitchBend {
            channel: 0,
            value: 12288,
        });
        assert!((e.synth_a.bend_cents - 350.0).abs() < 0.1);
        e.set_synth_pstick_law(false);
        assert!((e.synth_a.bend_cents - 600.0).abs() < 0.1);
        e.set_pstick_range(LayerId::SynthA, -12);
        assert!(
            (e.synth_a.bend_cents + 600.0).abs() < 0.1,
            "inverted before"
        );
    }

    #[test]
    fn synth_bend_scales_with_the_range_and_is_per_layer() {
        let mut e = Stage4Engine::new(48_000.0);
        e.pedals.pstick[4] = true;
        e.pedals.pstick[5] = true;
        e.set_pstick_range(LayerId::SynthA, 5);
        bend_up(&mut e);
        assert!((e.synth_a.bend_cents - 500.0).abs() < 0.1);
        assert!((e.synth_b.bend_cents - 200.0).abs() < 0.1, "B keeps 2");
        e.set_pstick_range(LayerId::SynthA, 12);
        assert!(
            (e.synth_a.bend_cents - 1200.0).abs() < 0.5,
            "re-derived at once"
        );
    }

    #[test]
    fn organ_and_piano_ignore_the_range_setting() {
        let mut e = Stage4Engine::new(48_000.0);
        for l in [LayerId::OrganA, LayerId::PianoA] {
            e.pedals.pstick[l as usize] = true;
            e.set_pstick_range(l, 12);
        }
        bend_up(&mut e);
        assert!((e.organ_a.bend_cents() - 200.0).abs() < 0.1);
        assert!((e.piano_a.bend_cents() - 200.0).abs() < 0.1);
    }

    #[test]
    fn an_out_of_range_field_write_is_clamped_when_applied() {
        let mut e = Stage4Engine::new(48_000.0);
        e.pedals.pstick[4] = true;
        e.pedals.pstick_range[4] = 0;
        bend_up(&mut e);
        e.refresh_pedal_routing();
        assert!((e.synth_a.bend_cents - 100.0).abs() < 0.1);
        e.pedals.pstick_range[4] = 127;
        e.refresh_pedal_routing();
        assert!((e.synth_a.bend_cents - 1200.0).abs() < 0.5);
    }
}
