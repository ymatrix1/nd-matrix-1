//! The per-frame mix of `Stage4Engine` after the FX racks (rotary bus, output routing, master).
//! [`super::block`] runs it last; the layers are [`super::generate`].
//!
//! Split out of `mod.rs` so the four-output mix (see `output_routing.rs`) has room. With the default
//! routing every source feeds outputs 1-2 in the order of the previous stereo mix, so the Main
//! pair is bit-identical (`output_routing::tests::default_routing_is_bit_identical_to_the_stereo_mix`
//! and the render hash tests).

use super::output_routing::LAYER_SOURCE;
use super::*;

impl Stage4Engine {
    /// Renders one frame of all four physical outputs `[1, 2, 3, 4]`. Outputs 1-2 are the Main
    /// pair that [`Self::render_frame`] returns. Allocation free. A block of one frame: longer
    /// buffers go through [`Self::process_block_multi`].
    pub fn render_frame_multi(&mut self) -> [f32; 4] {
        let mut out = [[0.0; 4]];
        self.render_chunk(&mut out);
        out[0]
    }

    /// FX1 bus gain of layer `i`: `1.0`, except with `--firmware-piano-fx1` on a piano layer that
    /// [`crate::piano::PianoLayer::takes_fx1_bus_word`]. It multiplies the whole layer, the
    /// engine's pedal noise included (the hardware's noise is a sample on the same bus; the native
    /// level of it is not matched). ASSUMED placement by default: behind the rack, next to the
    /// fader. EMPIRICAL placement with `--piano-fx1-front`: on the rack input, the level the LLE's
    /// first insert hears (D1621, `docs/research/wah-input-level.md`).
    pub(super) fn layer_bus_gain(&self, i: usize) -> f32 {
        let on_bus = match i {
            2 => self.piano_a.takes_fx1_bus_word(),
            3 => self.piano_b.takes_fx1_bus_word(),
            _ => false,
        };
        if self.firmware_piano_fx1 && on_bus {
            crate::level_chain::piano_fx1_bus_gain()
        } else {
            1.0
        }
    }

    /// The mix stage of frame `f` of the block: faders, rotary bus, routing, shared reverb, volume
    /// pedal and the Main master bus, on the racks' outputs.
    pub(super) fn mix_frame(&mut self, f: usize, ctrl: &MorphControllers) -> [f32; 4] {
        let dest = self
            .output_routing
            .destinations(self.rotary_follow_source());
        let mut acc = [0.0f32; 4];
        // Share of the layers' output that skips the shared reverb (bypassed racks, GLOBAL Reverb only).
        let mut dry = [0.0f32; 4];
        let global_reverb = self.fx_sharing.reverb_global.is_some();
        let mut rot_in = 0.0f32;
        let mut rot_used = false;

        for i in 0..7 {
            let [fx_l, fx_r] = self.block.layers[i][f];
            let level = self.layer_levels[i].evaluate(ctrl);
            // organ layers follow the firmware level law `(v / 127)^2` when it is selected
            let level = match i {
                0 => self.organ_a.level_law().layer_gain(level),
                1 => self.organ_b.level_law().layer_gain(level),
                2 => crate::piano::downstream::layer_gain(level, self.piano_a.firmware_layer_law),
                3 => crate::piano::downstream::layer_gain(level, self.piano_b.firmware_layer_law),
                _ => crate::piano::downstream::layer_gain(level, self.synth_layer_law),
            };
            // `delay_bus_scale`: the rack already applied what the firmware has in front of its
            // delay (organ fader, piano bus word).
            let in_rack = self.fx_chains[i].firmware_fx.delay_bus_scale;
            let level = if in_rack && i < 2 { 1.0 } else { level };
            let bus = if in_rack || self.piano_fx1_front {
                1.0
            } else {
                self.layer_bus_gain(i)
            };
            let gain = level * self.program_gain * bus * self.layer_monitor.next(i);
            // A rack that is bypassed (or fading, the 5 ms ramp) passes its input dry: only its wet
            // `share` takes the TO ROTARY route or feeds the shared reverb, the rest joins the mix
            // at once, so switching the power is a crossfade, not a switch.
            let share = self.block.wet_share[i][f];
            let skip = 1.0 - share;
            // TO ROTARY (Piano / Synth layers): the mono sum after the fader feeds the shared rotary.
            // ASSUMED: mono sum at engine level, the firmware feed of a piano / synth layer is not
            // traced (`docs/research/leslie-bus.md`, also for the opt-in firmware Leslie there).
            if i >= 2 && self.fx_chains[i].amp_cabinet == AmpCabinet::ToRotary {
                rot_in += 0.5 * (fx_l + fx_r) * gain * share;
                rot_used = true;
                if skip > 0.0 {
                    let bus = if global_reverb { &mut dry } else { &mut acc };
                    dest[LAYER_SOURCE[i]].add(bus, fx_l * gain * skip, fx_r * gain * skip);
                }
                continue;
            }
            if global_reverb && skip > 0.0 {
                // Only the wet share feeds the shared reverb; the dry share joins after it.
                dest[LAYER_SOURCE[i]].add(&mut dry, fx_l * gain * skip, fx_r * gain * skip);
                dest[LAYER_SOURCE[i]].add(&mut acc, fx_l * gain * share, fx_r * gain * share);
            } else {
                dest[LAYER_SOURCE[i]].add(&mut acc, fx_l * gain, fx_r * gain);
            }
        }
        if rot_used {
            self.rotary_bus.mirror_rotary_settings(&self.organ_a);
            let [rl, rr] = self.rotary_bus.process_external_rotary(rot_in);
            dest[super::output_routing::SRC_ROTARY].add(&mut acc, rl, rr);
        }
        if global_reverb {
            self.global_reverb.apply_morph(ctrl);
            [acc[0], acc[1]] = self.global_reverb.process_reverb_frame([acc[0], acc[1]]);
            // The bypassed share of the racks joins after the reverb: it neither feeds nor hears it.
            for (a, d) in acc.iter_mut().zip(dry) {
                *a += d;
            }
        }

        let target = self.master_volume_gain();
        let volume = self.volume_smoother.next(target);
        if volume != 1.0 {
            for a in &mut acc {
                *a *= volume;
            }
        }
        // CC10 balance on both output pairs (`firmware_cc.rs`).
        let pan = self.next_pan_gains();
        if pan != [1.0, 1.0] {
            for (i, a) in acc.iter_mut().enumerate() {
                *a *= pan[i % 2];
            }
        }
        // The master bus (compressor, EQ) and Mono Output act on the Main pair (ASSUMED).
        let trim = self.output_routing.trim_gains();
        // Mono Output puts the mid of both channels on each, so either boost applies to it.
        let main_trim = if self.settings.mono_output {
            [trim[0].max(trim[1]); 2]
        } else {
            [trim[0], trim[1]]
        };
        let main = self
            .master_bus
            .process_frame_trimmed([acc[0], acc[1]], main_trim);
        let main = if self.settings.mono_output {
            let mid = 0.5 * (main[0] + main[1]);
            [mid, mid]
        } else {
            main
        };
        let sub = self
            .master_bus
            .sub_frame([acc[2], acc[3]], [trim[2], trim[3]]);
        [main[0] * trim[0], main[1] * trim[1], sub[0], sub[1]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_engine_renders_four_silent_outputs() {
        let mut e = Stage4Engine::new(48_000.0);
        for _ in 0..16 {
            assert_eq!(e.render_frame_multi(), [0.0; 4]);
        }
    }

    #[test]
    fn sub_outputs_hard_clip_at_full_scale_like_the_main_pair() {
        let mut e = Stage4Engine::new(44_100.0);
        e.scene.scene_1_mask = 1 << LayerId::PianoA as u8;
        e.output_routing.global_out[2] = 1; // Piano A -> 3-4
        e.program_gain = 1000.0;
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 127,
        });
        let mut peak = 0.0f32;
        for _ in 0..4096 {
            let f = e.render_frame_multi();
            peak = peak.max(f[2].abs()).max(f[3].abs());
        }
        assert_eq!(peak, 1.0, "a hot Sub pair stops at full scale, never above");
    }

    #[test]
    fn mono_output_with_one_trim_boosted_stays_within_full_scale() {
        let mut e = Stage4Engine::new(44_100.0);
        e.scene.scene_1_mask = 1 << LayerId::PianoA as u8;
        e.program_gain = 1000.0;
        e.output_routing.trim_db[1] = 12.0;
        e.set_global_settings(GlobalSettings {
            mono_output: true,
            ..GlobalSettings::default()
        });
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 127,
        });
        let mut peak = 0.0f32;
        for _ in 0..4096 {
            let f = e.render_frame_multi();
            peak = peak.max(f[0].abs()).max(f[1].abs());
        }
        assert!(peak > 0.9 && peak <= 1.000_001, "{peak}");
    }

    #[test]
    fn mono_output_acts_on_the_main_pair_only() {
        let mut e = Stage4Engine::new(44_100.0);
        e.scene.scene_1_mask = 1 << LayerId::PianoA as u8;
        e.output_routing.global_out[2] = 6; // 12+34
        e.set_global_settings(GlobalSettings {
            mono_output: true,
            ..GlobalSettings::default()
        });
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        let mut sub_differs = false;
        for _ in 0..4096 {
            let f = e.render_frame_multi();
            assert_eq!(f[0], f[1]);
            sub_differs |= f[2] != f[3];
        }
        assert!(sub_differs, "the sub pair keeps its stereo image");
    }

    #[test]
    fn synth_layer_law_squares_the_fader_only_when_selected() {
        let rms = |law: bool| {
            let mut e = Stage4Engine::new(44_100.0);
            e.scene.scene_1_mask = 1 << LayerId::SynthA as u8;
            e.synth_layer_law = law;
            e.layer_levels[LayerId::SynthA as usize] = MorphParameter::new(0.5);
            e.handle_midi(MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            });
            let mut sum = 0.0f64;
            for _ in 0..8192 {
                let f = e.render_frame_multi();
                sum += f64::from(f[0]) * f64::from(f[0]) + f64::from(f[1]) * f64::from(f[1]);
            }
            sum.sqrt()
        };
        let (linear, squared) = (rms(false), rms(true));
        assert!(linear > 0.0, "the synth sounds");
        assert!(
            (squared / linear - 0.5).abs() < 0.02,
            "{}",
            squared / linear
        );
    }

    /// The layer level law has no pan in it: the fader scales both channels alike, so the L / R
    /// energy ratio of a held note does not depend on the layer level. The program's layer pan is
    /// a separate stage (`synth/layer_pan.rs`).
    #[test]
    fn synth_layer_level_has_no_pan() {
        let lr = |level: f32| {
            let mut e = Stage4Engine::new(44_100.0);
            e.scene.scene_1_mask = 1 << LayerId::SynthA as u8;
            e.layer_levels[LayerId::SynthA as usize] = MorphParameter::new(level);
            e.handle_midi(MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            });
            let (mut l, mut r) = (0.0f64, 0.0f64);
            for _ in 0..8192 {
                let f = e.render_frame_multi();
                l += f64::from(f[0]) * f64::from(f[0]);
                r += f64::from(f[1]) * f64::from(f[1]);
            }
            assert!(l > 0.0 && r > 0.0);
            l / r
        };
        let (a, b) = (lr(67.0 / 127.0), lr(25.0 / 127.0));
        assert!((a / b - 1.0).abs() < 1e-3, "{a} {b}");
    }

    #[test]
    fn piano_fx1_words_apply_to_npno_sounds_on_the_receiver_chain_only() {
        use crate::piano::npno_level::{test_image, NpnoLevel};
        use crate::piano::NpnoSound;
        // a sample sound with a level model, as an `.npno` load gives
        let pcm: Vec<f32> = (0..22_050)
            .map(|n| (n as f32 * 0.05).sin() * 0.25)
            .collect();
        let mut npno = NpnoSound::new_synthetic("t", 60, &pcm, 44_100.0);
        let image = test_image(60, &[(0, 66, 0)], 40);
        npno.firmware_level = NpnoLevel::parse(&image).map(std::sync::Arc::new);
        assert!(npno.firmware_level.is_some());
        let npno = std::sync::Arc::new(npno);
        let render = |sample: bool, chain: bool, ring: bool, fx1: bool| {
            let mut e = Stage4Engine::new(44_100.0);
            e.scene.scene_1_mask = 1 << LayerId::PianoA as u8;
            if sample {
                e.piano_a.set_sound(Some(std::sync::Arc::clone(&npno)));
            }
            e.piano_a.receiver_chain_scale = chain;
            e.piano_a.smp_ring_scale = ring;
            e.firmware_piano_fx1 = fx1;
            e.master_bus.compressor_amount = 0.0;
            e.layer_levels[LayerId::PianoA as usize] = MorphParameter::new(0.25);
            e.handle_midi(MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 40,
            });
            (0..4096)
                .map(|_| e.render_frame_multi()[0])
                .collect::<Vec<_>>()
        };
        let (off, on) = (
            render(true, true, false, false),
            render(true, true, false, true),
        );
        assert!(off.iter().any(|v| *v != 0.0), "the sample sounds");
        for (a, b) in off.iter().zip(&on) {
            assert!((b - a * 2.85).abs() <= 1e-6 + a.abs() * 1e-5, "{a} {b}");
        }
        // inert, bit for bit: without the chain, on the ring unit, and on the built-in tone
        for (sample, chain, ring) in [
            (true, false, false),
            (true, true, true),
            (false, true, false),
        ] {
            assert_eq!(
                render(sample, chain, ring, false),
                render(sample, chain, ring, true),
                "{sample} {chain} {ring}"
            );
        }
    }

    #[test]
    fn piano_layer_law_squares_the_fader_only_when_selected() {
        let rms = |law: bool| {
            let mut e = Stage4Engine::new(44_100.0);
            e.scene.scene_1_mask = 1 << LayerId::PianoA as u8;
            e.piano_a.firmware_layer_law = law;
            e.layer_levels[LayerId::PianoA as usize] = MorphParameter::new(0.5);
            e.handle_midi(MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            });
            let mut sum = 0.0f64;
            for _ in 0..8192 {
                let f = e.render_frame_multi();
                sum += f64::from(f[0]) * f64::from(f[0]) + f64::from(f[1]) * f64::from(f[1]);
            }
            sum.sqrt()
        };
        let (linear, squared) = (rms(false), rms(true));
        assert!(linear > 0.0, "the piano sounds");
        // level 0.5: linear 0.5, firmware law 0.25 (the engine path is linear after the fader)
        assert!(
            (squared / linear - 0.5).abs() < 0.02,
            "{}",
            squared / linear
        );
    }
}
