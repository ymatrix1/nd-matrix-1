//! The organ run options a fresh layer takes over from the layer it replaces (Layer Init).
//!
//! Run options come from the command line or the firmware panel (`FirmwareOptions`), not from the
//! program, and the standalone sends them only once. A new run option on `OrganLayer` belongs in
//! [`OrganLayer::keep_run_switches`].

use super::rotary_cabinet::RotaryCabinet;
use super::OrganLayer;

impl OrganLayer {
    /// Takes over the run options of `old`, the layer this fresh one replaces. Call it before
    /// `swap_engine_owned`, which moves over the firmware Leslie, the B3 processor's fast choice
    /// and the stages of the options that are on. Control thread only (`set_b3_tail` selects wheel
    /// tables); it reads no file.
    pub(crate) fn keep_run_switches(&mut self, old: &OrganLayer) {
        self.tonewheel_source = old.tonewheel_source;
        self.output_level = old.output_level;
        self.key_click_enabled = old.key_click_enabled;
        // the Classic opt-outs of the D292 and D225 firmware defaults
        self.legacy_vox = old.legacy_vox;
        self.legacy_b3 = old.legacy_b3;
        self.set_measured_tick(old.measured_tick());
        self.set_vox_key_queue(old.vox_key_queue());
        self.set_b3_tail(old.b3_tail);
        self.keep_b3_wheel_law(old);
        self.keep_b3_key_weights(old);
        self.keep_b3_percussion_weights(old);
        self.keep_pipe2_wave(old);
        // fields, not the setters: a setter would load the stage that `swap_engine_owned` hands over
        self.farfisa_processor = old.farfisa_processor;
        self.b3_bass_processor = old.b3_bass_processor;
        self.b3_bass_exact = old.b3_bass_exact;
        self.b3_fw_processor = old.b3_fw_processor;
        self.set_percussion_fw_gain(old.percussion_fw_gain_on());
        self.set_percussion_fw_env(old.percussion_fw_env_on());
        self.rotary_drive_unity = old.rotary_drive_unity;
        self.rotary_drive_scaled = old.rotary_drive_scaled;
        // a new filter: the cabinet starts with no history, like the rest of the fresh layer
        self.rotary_cabinet = old
            .rotary_cabinet
            .is_some()
            .then(|| RotaryCabinet::new(self.sample_rate));
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::{LayerInitTarget, Stage4Engine};
    use crate::organ::b3_bass_fw::synthetic_image as bass_image;
    use crate::organ::farfisa_fw::synthetic_image as farfisa_image;
    use crate::organ::{OrganLayer, OrganModel, OutputLevel, ToneWheelSource};
    use crate::render_opts::{FirmwareOptions, RotaryDrive};

    /// Every organ run option that needs no OS update file, away from its default.
    fn options(rotary_drive: RotaryDrive) -> FirmwareOptions {
        FirmwareOptions {
            tone_source: Some(ToneWheelSource::Legacy),
            organ_key_click: Some(false),
            b3_tail: Some(false),
            farfisa_processor: Some(true),
            b3_bass_processor: Some(true),
            b3_bass_exact: Some(true),
            b3_processor: Some(true),
            b3_processor_fast: Some(true),
            b3_percussion_gain: Some(true),
            b3_percussion_envelope: Some(true),
            rotary_drive,
            organ_level: OutputLevel::Firmware,
            rotary_cabinet: true,
            vox_key_queue: Some(true),
            measured_tick: false,
            legacy_b3: true,
            legacy_vox: true,
            ..FirmwareOptions::default()
        }
    }

    /// The run options of a layer by name, so a failure says which one was dropped.
    fn switches(o: &OrganLayer) -> [(&'static str, String); 17] {
        let s = |v: &dyn std::fmt::Debug| format!("{v:?}");
        [
            ("tonewheel_source", s(&o.tonewheel_source)),
            ("key_click", s(&o.key_click_enabled)),
            ("b3_tail", s(&o.b3_tail)),
            ("farfisa_processor", s(&o.farfisa_processor)),
            ("b3_bass_processor", s(&o.b3_bass_processor_on())),
            ("b3_bass_exact", s(&o.b3_bass_exact_on())),
            ("b3_processor", s(&o.b3_processor_on())),
            ("b3_processor_fast", s(&o.b3_processor_fast_on())),
            ("percussion_fw_gain", s(&o.percussion_fw_gain_on())),
            ("percussion_fw_env", s(&o.percussion_fw_env_on())),
            ("rotary_drive_unity", s(&o.rotary_drive_unity)),
            ("rotary_drive_scaled", s(&o.rotary_drive_scaled)),
            ("output_level", s(&o.output_level)),
            ("rotary_cabinet", s(&o.rotary_cabinet.is_some())),
            ("vox_key_queue", s(&o.vox_key_queue())),
            ("measured_tick", s(&o.measured_tick())),
            ("legacy_b3_vox", s(&(o.legacy_b3, o.legacy_vox))),
        ]
    }

    #[test]
    fn organ_layer_init_keeps_every_run_option() {
        for target in [LayerInitTarget::OrganAb, LayerInitTarget::All] {
            for drive in [RotaryDrive::Unity, RotaryDrive::Scaled] {
                let mut e = Stage4Engine::new(48_000.0);
                options(drive).apply_exact(&mut e);
                let before = [switches(&e.organ_a), switches(&e.organ_b)];
                e.layer_init(target);
                let after = [switches(&e.organ_a), switches(&e.organ_b)];
                assert_eq!(after, before, "{target:?} {drive:?}");
            }
        }
    }

    /// An engine whose organ layers hold the synthetic stages, parked as after
    /// `reserve_audio_stages` with an OS update file.
    fn reserved_engine() -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        for o in [&mut e.organ_a, &mut e.organ_b] {
            o.reserve_synthetic_parts(&bass_image(), &farfisa_image());
        }
        e
    }

    fn assert_stages_play(o: &mut OrganLayer) {
        assert!(o.b3_firmware_loaded(), "B3 stage");
        assert!(o.b3_bass_firmware_loaded(), "B3 Bass stage");
        assert!(o.farfisa_firmware_loaded(), "Farfisa stage");
        o.model = OrganModel::B3;
        o.b3_bass_mode = false;
        assert!(o.b3_fw_active(), "the B3 stage replaces the drawbar sum");
    }

    #[test]
    fn organ_layer_init_keeps_the_stages_playing() {
        let mut e = reserved_engine();
        for o in [&mut e.organ_a, &mut e.organ_b] {
            o.set_b3_processor(true);
            o.set_b3_bass_processor(true);
            o.set_farfisa_processor(true);
            assert_stages_play(o);
        }
        e.layer_init(LayerInitTarget::OrganAb);
        assert_stages_play(&mut e.organ_a);
        assert_stages_play(&mut e.organ_b);
    }

    /// Offline engines and tests never reserve: the installed stage moves to the fresh layer.
    #[test]
    fn organ_layer_init_keeps_the_stage_of_an_unreserved_layer() {
        let mut e = Stage4Engine::new(48_000.0);
        e.organ_a.set_b3_processor_with(true, Some(&bass_image()));
        e.layer_init(LayerInitTarget::OrganAb);
        assert!(e.organ_a.b3_processor_on() && e.organ_a.b3_firmware_loaded());
        assert!(!e.organ_b.b3_processor_on() && !e.organ_b.b3_firmware_loaded());
    }
}
