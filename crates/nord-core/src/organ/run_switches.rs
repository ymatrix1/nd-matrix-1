//! The organ run options a layer takes over from the layer it replaces (Layer Init, Undo / Redo,
//! paste and recall).
//!
//! Run options come from the command line or the firmware panel (`FirmwareOptions`), not from the
//! program, and the standalone sends them only once. A new run option on `OrganLayer` belongs in
//! [`OrganLayer::exchange_run_switches`].

use std::mem::swap;

use super::rotary_cabinet::RotaryCabinet;
use super::OrganLayer;

impl OrganLayer {
    /// Exchanges the run options of the two layers. Call it on the incoming layer with the layer it
    /// replaces, before `swap_engine_owned`, which moves over the firmware Leslie, the B3
    /// processor's fast choice and the stages of the options that are on. Only swaps and plain
    /// writes, so it neither allocates nor frees: it is safe in `Stage4Engine::swap_state`.
    pub(crate) fn exchange_run_switches(&mut self, other: &mut OrganLayer) {
        swap(&mut self.tonewheel_source, &mut other.tonewheel_source);
        swap(&mut self.output_level, &mut other.output_level);
        swap(&mut self.key_click_enabled, &mut other.key_click_enabled);
        swap(&mut self.b3_synthetic_click, &mut other.b3_synthetic_click);
        swap(
            &mut self.pipe_synthetic_click,
            &mut other.pipe_synthetic_click,
        );
        // the Classic opt-outs of the D292 and D225 firmware defaults
        swap(&mut self.legacy_vox, &mut other.legacy_vox);
        swap(&mut self.legacy_b3, &mut other.legacy_b3);
        let (mine, theirs) = (self.measured_tick(), other.measured_tick());
        self.set_measured_tick(theirs);
        other.set_measured_tick(mine);
        let (mine, theirs) = (self.vox_key_queue(), other.vox_key_queue());
        self.set_vox_key_queue(theirs);
        other.set_vox_key_queue(mine);
        // the wheel tables go with the choice; `set_b3_tail` would build them
        if self.b3_tail != other.b3_tail {
            swap(&mut self.b3_tail, &mut other.b3_tail);
            swap(&mut self.b3_wheels, &mut other.b3_wheels);
            swap(&mut self.b3_synced, &mut other.b3_synced);
        }
        self.b3_weights.exchange_tables(&mut other.b3_weights);
        self.tone_bank.swap_alt_table(&mut other.tone_bank); // the Pipe 2 wave
        std::mem::swap(&mut self.pipe_steps, &mut other.pipe_steps);
        self.tone_bank.invalidate();
        other.tone_bank.invalidate();
        // fields, not the setters: a setter would load the stage that `swap_engine_owned` hands over
        swap(&mut self.farfisa_processor, &mut other.farfisa_processor);
        swap(&mut self.b3_bass_processor, &mut other.b3_bass_processor);
        swap(&mut self.b3_bass_exact, &mut other.b3_bass_exact);
        swap(&mut self.b3_bass_leak, &mut other.b3_bass_leak);
        swap(&mut self.b3_fw_processor, &mut other.b3_fw_processor);
        swap(&mut self.percussion_b3_only, &mut other.percussion_b3_only);
        let (mine, theirs) = (self.b3_top_fold_on(), other.b3_top_fold_on());
        self.set_b3_top_fold(theirs);
        other.set_b3_top_fold(mine);
        swap(
            &mut self.percussion_soft_dry,
            &mut other.percussion_soft_dry,
        );
        let (mine, theirs) = (self.percussion_fw_gain_on(), other.percussion_fw_gain_on());
        self.set_percussion_fw_gain(theirs);
        other.set_percussion_fw_gain(mine);
        let (mine, theirs) = (self.percussion_fw_env_on(), other.percussion_fw_env_on());
        self.set_percussion_fw_env(theirs);
        other.set_percussion_fw_env(mine);
        // options only the tools set; the panel and plugin sound edits stay with the stored layer
        swap(&mut self.drawbar_law, &mut other.drawbar_law);
        swap(&mut self.weight_mode, &mut other.weight_mode);
        swap(&mut self.weight_level, &mut other.weight_level);
        swap(&mut self.vibrato_link, &mut other.vibrato_link);
        swap(&mut self.rotary_drive_unity, &mut other.rotary_drive_unity);
        swap(
            &mut self.rotary_drive_scaled,
            &mut other.rotary_drive_scaled,
        );
        swap(&mut self.rotary_cabinet, &mut other.rotary_cabinet);
        swap(
            &mut self.firmware_pipe_velocity,
            &mut other.firmware_pipe_velocity,
        );
        swap(
            &mut self.firmware_b3_chain_swell,
            &mut other.firmware_b3_chain_swell,
        );
    }

    /// [`Self::exchange_run_switches`] for Layer Init: the cabinet starts with no history, like the
    /// rest of the fresh layer. `old` is dropped or overwritten afterwards.
    pub(crate) fn keep_run_switches(&mut self, old: &mut OrganLayer) {
        self.exchange_run_switches(old);
        if self.rotary_cabinet.is_some() {
            self.rotary_cabinet = Some(RotaryCabinet::new(self.sample_rate));
        }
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
            farfisa_vibrato: Some(true),
            pipe_vibrato: Some(true),
            b3_bass_processor: Some(true),
            b3_bass_exact: Some(true),
            b3_bass_leak: Some(true),
            percussion_b3_only: Some(true),
            b3_percussion_soft_dry: false,
            b3_top_fold: false,
            b3_processor: Some(true),
            b3_processor_fast: Some(true),
            b3_voice_alloc: Some(true),
            b3_scanner_only: Some(true),
            b3_percussion_gain: Some(true),
            b3_percussion_envelope: Some(true),
            rotary_drive,
            organ_level: OutputLevel::Firmware,
            rotary_cabinet: true,
            pipe_velocity: true,
            b3_chain_swell: true,
            vox_key_queue: Some(true),
            pipe_key_click: Some(false),
            measured_tick: false,
            legacy_b3: true,
            legacy_vox: true,
            ..FirmwareOptions::default()
        }
    }

    /// The run options of a layer by name, so a failure says which one was dropped.
    fn switches(o: &OrganLayer) -> [(&'static str, String); 29] {
        let s = |v: &dyn std::fmt::Debug| format!("{v:?}");
        [
            ("tonewheel_source", s(&o.tonewheel_source)),
            ("key_click", s(&o.key_click_enabled)),
            ("b3_synthetic_click", s(&o.b3_synthetic_click)),
            ("pipe_synthetic_click", s(&o.pipe_synthetic_click)),
            ("b3_tail", s(&o.b3_tail)),
            ("farfisa_processor", s(&o.farfisa_processor)),
            ("farfisa_vibrato", s(&o.farfisa_vibrato_on())),
            ("pipe_vibrato", s(&o.pipe_vibrato_on())),
            ("b3_bass_processor", s(&o.b3_bass_processor_on())),
            ("b3_bass_exact", s(&o.b3_bass_exact_on())),
            ("b3_bass_leak", s(&o.b3_bass_leak_on())),
            ("percussion_b3_only", s(&o.percussion_b3_only_on())),
            ("percussion_soft_dry", s(&o.percussion_soft_dry_on())),
            ("b3_top_fold", s(&o.b3_top_fold_on())),
            ("b3_processor", s(&o.b3_processor_on())),
            ("b3_processor_fast", s(&o.b3_processor_fast_on())),
            ("b3_voice_alloc", s(&o.b3_voice_alloc_on())),
            ("b3_scanner_only", s(&o.b3_scanner_only_on())),
            ("percussion_fw_gain", s(&o.percussion_fw_gain_on())),
            ("percussion_fw_env", s(&o.percussion_fw_env_on())),
            ("rotary_drive_unity", s(&o.rotary_drive_unity)),
            ("rotary_drive_scaled", s(&o.rotary_drive_scaled)),
            ("output_level", s(&o.output_level)),
            ("rotary_cabinet", s(&o.rotary_cabinet.is_some())),
            ("vox_key_queue", s(&o.vox_key_queue())),
            ("measured_tick", s(&o.measured_tick())),
            ("pipe_velocity", s(&o.firmware_pipe_velocity)),
            ("b3_chain_swell", s(&o.firmware_b3_chain_swell)),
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
