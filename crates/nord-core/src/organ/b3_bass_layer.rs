//! `OrganLayer` hooks of the firmware Bass stage (`b3_bass_stage.rs`): the switches, the key hook
//! and the output.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9. Opt-in (`--b3-bass-processor on`).

use super::b3_bass_fw::{from_env, BassImage};
use super::b3_bass_stage::B3BassStage;
use super::{OrganLayer, OrganModel, ToneWheelSource};
use crate::engine::TonewheelMode;

impl OrganLayer {
    /// Switches the Bass processor stage (setup time: allocates the stage on first use). Turning
    /// it on selects the plain wheel tables (no B3 tail): the stage replaces the tail for this
    /// model.
    ///
    /// The routines and their DM image come from the user's own OS update file, named by
    /// `NS4_WAVE_TABLES` or the saved app setting (D128, D129). Without a readable file the stage
    /// is not built: `b3_bass_processor` stays as requested, [`Self::b3_bass_firmware_loaded`] is
    /// `false`, the tail is left alone and the layer plays the stage-off model (D22).
    pub fn set_b3_bass_processor(&mut self, on: bool) {
        if on && self.b3_bass.is_none() {
            self.b3_bass = self.parts.b3_bass.take();
            if let Some(stage) = self.b3_bass.as_mut() {
                stage.set_fast(!self.b3_bass_exact);
            }
        }
        let image = if on && self.b3_bass.is_none() && self.parts.may_load() {
            from_env().ok().flatten()
        } else {
            None
        };
        self.set_b3_bass_processor_with(on, image.as_deref());
    }

    /// [`Self::set_b3_bass_processor`] with an explicit image (`None`: no OS update file).
    pub(super) fn set_b3_bass_processor_with(&mut self, on: bool, image: Option<&BassImage>) {
        self.b3_bass_processor = on;
        if on {
            if let (None, Some(image)) = (&self.b3_bass, image) {
                let mut stage = B3BassStage::new(image);
                stage.set_fast(!self.b3_bass_exact);
                self.b3_bass = Some(Box::new(stage));
            }
            if self.b3_bass.is_some() {
                self.set_b3_tail(false);
            }
        }
    }

    /// Chooses the exact (bit identical, slower) native Bass routines instead of the fast f64
    /// ones, which are the default when the stage is on (`--b3-bass-exact on`, D299).
    pub fn set_b3_bass_exact(&mut self, exact: bool) {
        self.b3_bass_exact = exact;
        if let Some(stage) = self.b3_bass.as_mut() {
            stage.set_fast(!exact);
        }
    }

    /// Whether the exact Bass routines are chosen (`--b3-bass-exact on`).
    pub fn b3_bass_exact_on(&self) -> bool {
        self.b3_bass_exact
    }

    /// Adds the ARM's periodic tonewheel leakage to the windows of the Bass stage, after the
    /// global Tonewheel Mode of the Sound menu (`--b3-bass-leak on`; off by default).
    pub fn set_b3_bass_leak(&mut self, on: bool) {
        self.b3_bass_leak = on;
    }

    /// Whether the Bass leakage is switched on (`--b3-bass-leak on`).
    pub fn b3_bass_leak_on(&self) -> bool {
        self.b3_bass_leak
    }

    /// The Tonewheel Mode the stage leaks with.
    fn b3_bass_leak_mode(&self) -> TonewheelMode {
        if self.b3_bass_leak {
            self.globals.tonewheel_mode
        } else {
            TonewheelMode::Clean
        }
    }

    /// `true` when the firmware Bass stage exists (the OS update file was read); `false` when it
    /// was switched on without one and the stage-off model plays.
    pub fn b3_bass_firmware_loaded(&self) -> bool {
        self.b3_bass.is_some()
    }

    /// Whether the Bass processor stage is switched on (`--b3-bass-processor on`).
    pub fn b3_bass_processor_on(&self) -> bool {
        self.b3_bass_processor
    }

    /// `true` when the Bass stage replaces the drawbar sum of this layer.
    pub(super) fn b3_bass_active(&self) -> bool {
        self.b3_bass_processor
            && self.b3_bass.is_some()
            && self.model == OrganModel::B3
            && self.b3_bass_mode
            && !self.b3_tail
            && self.effective_tone_source() == ToneWheelSource::B3Wheels
    }

    /// `true` while the stage still carries signal.
    pub(super) fn b3_bass_sounding(&self) -> bool {
        self.b3_bass_active() && self.b3_bass.as_ref().is_some_and(|b| b.active())
    }

    /// Key event hook of `note_on` / `note_off`.
    pub(super) fn b3_bass_key(&mut self, note: usize, down: bool) {
        let oct = i32::from(self.octave_steps()) * 12;
        let drawbars = *self.active_drawbars();
        let third = self.percussion_third_harmonic;
        if let Some(b) = self.b3_bass.as_mut() {
            if down {
                b.set_registration(&drawbars, third);
                b.note_on(note, note as i32 + oct);
            } else {
                b.note_off(note);
            }
        }
    }

    /// Output of the Bass stage (level law of the B3 weight path).
    pub(super) fn sum_b3_bass(&mut self) -> f32 {
        let level = super::b3_weights::DRY_GAIN * self.level_law().bus_gain();
        let fs = self.sample_rate;
        let drawbars = *self.active_drawbars();
        let third = self.percussion_third_harmonic;
        let leak = self.b3_bass_leak_mode();
        level
            * self.b3_bass.as_mut().map_or(0.0, |b| {
                b.set_leak(leak);
                b.set_registration(&drawbars, third);
                b.process(fs)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::super::b3_bass_fw::synthetic_image;
    use super::*;

    const FS: f32 = 48_000.0;

    fn layer(image: &BassImage) -> OrganLayer {
        let mut o = OrganLayer::new(FS);
        o.model = OrganModel::B3;
        o.b3_bass_mode = true;
        o.tonewheel_source = ToneWheelSource::B3Wheels;
        o.set_b3_bass_processor_with(true, Some(image));
        o
    }

    #[test]
    fn stage_is_off_by_default_and_needs_bass_mode_and_b3_wheels() {
        let o = OrganLayer::new(FS);
        assert!(!o.b3_bass_active());
        let mut o = layer(&synthetic_image());
        assert!(o.b3_bass_active());
        o.b3_bass_mode = false;
        assert!(!o.b3_bass_active());
        o.b3_bass_mode = true;
        o.set_b3_tail(true);
        assert!(!o.b3_bass_active());
    }

    #[test]
    fn without_an_image_the_stage_is_not_built_and_the_layer_keeps_its_tail() {
        // D128: no OS update file, no firmware stage; the layer plays the stage-off model (D22)
        let mut o = OrganLayer::new(FS);
        o.model = OrganModel::B3;
        o.b3_bass_mode = true;
        o.tonewheel_source = ToneWheelSource::B3Wheels;
        o.set_b3_tail(true);
        let before = (0..200).map(|_| o.render_frame()[0]).collect::<Vec<f32>>();
        o.set_b3_bass_processor_with(true, None);
        assert!(o.b3_bass_processor_on(), "the request is kept");
        assert!(!o.b3_bass_firmware_loaded() && !o.b3_bass_active() && !o.b3_bass_sounding());
        assert!(o.b3_tail, "the tail stays: no stage replaces it");
        let mut off = OrganLayer::new(FS);
        off.model = OrganModel::B3;
        off.b3_bass_mode = true;
        off.tonewheel_source = ToneWheelSource::B3Wheels;
        off.set_b3_tail(true);
        let reference = (0..200)
            .map(|_| off.render_frame()[0])
            .collect::<Vec<f32>>();
        assert_eq!(before, reference, "idle renders are identical");
        o.set_b3_bass_processor_with(true, Some(&synthetic_image()));
        assert!(o.b3_bass_firmware_loaded() && !o.b3_tail);
    }

    #[test]
    fn the_leak_switch_reaches_the_windows_of_the_stage() {
        // 16' window of wheel 25: no key of the test sounds it, so only the leakage writes it
        const SILENT: u32 = 0x9_51F1 + 25;
        let word = |o: &OrganLayer| o.b3_bass.as_ref().unwrap().machine().rd(SILENT);
        // 2000 frames at 48 kHz are about 1000 ARM ticks: four runs of the routine
        let run = |o: &mut OrganLayer| (0..2000).for_each(|_| _ = o.render_frame());
        for mode in [TonewheelMode::Vintage1, TonewheelMode::Vintage2] {
            let mut o = layer(&synthetic_image());
            o.globals.tonewheel_mode = mode;
            o.note_on(36);
            run(&mut o);
            assert_eq!(word(&o), 0, "off by default");
            o.set_b3_bass_leak(true); // under the held key, with no new key event
            run(&mut o);
            assert_ne!(word(&o), 0, "the periodic run adds the leakage ({mode:?})");
            o.b3_bass.as_mut().unwrap().release_all();
            assert_eq!(word(&o), 0, "releasing the stage takes it back ({mode:?})");
        }
    }
}
