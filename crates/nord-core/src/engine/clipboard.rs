//! MON/COPY, PASTE and SWAP (manual p.43-44): copy a Layer, an Effect chain, a Morph or a whole
//! Program, paste it elsewhere, or swap two Layers of the same program.
//!
//! The clipboard lives in `Stage4Engine::clipboard` and survives program changes, so a copy can
//! be pasted into another program. Everything here allocates: control thread only.

use super::snapshot::{released_organ, released_piano, released_synth};
use super::*;

/// Why a paste or swap was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardError {
    /// Nothing was copied.
    Empty,
    /// The clipboard holds another kind of item (or a layer of another section).
    Mismatch,
}

#[derive(Debug, Clone)]
enum LayerPanel {
    Organ(Box<OrganLayer>),
    Piano(Box<PianoLayer>),
    Synth(Box<SynthLayer>),
}

/// A copied layer: its panel state, its FX chain parameters and its level.
#[derive(Debug, Clone)]
pub struct LayerClip {
    panel: LayerPanel,
    fx: FxParams,
    level: MorphParameter,
    cutoff: Option<MorphParameter>,
}

impl LayerClip {
    /// Section the copied layer came from; a layer can only be pasted into the same section.
    pub fn section(&self) -> Section {
        match self.panel {
            LayerPanel::Organ(_) => Section::Organ,
            LayerPanel::Piano(_) => Section::Piano,
            LayerPanel::Synth(_) => Section::Synth,
        }
    }
}

/// Contents of the copy buffer.
#[derive(Debug, Clone)]
pub enum Clip {
    Layer(LayerClip),
    Fx(FxParams),
    Morph(MorphClip),
    Program(Box<ProgramState>),
}

impl Stage4Engine {
    /// Reads layer `id` with notes released (control thread).
    pub fn capture_layer(&self, id: LayerId) -> LayerClip {
        let panel = match id {
            LayerId::OrganA => LayerPanel::Organ(released_organ(&self.organ_a)),
            LayerId::OrganB => LayerPanel::Organ(released_organ(&self.organ_b)),
            LayerId::PianoA => LayerPanel::Piano(released_piano(&self.piano_a)),
            LayerId::PianoB => LayerPanel::Piano(released_piano(&self.piano_b)),
            LayerId::SynthA => LayerPanel::Synth(released_synth(&self.synth_a)),
            LayerId::SynthB => LayerPanel::Synth(released_synth(&self.synth_b)),
            LayerId::SynthC => LayerPanel::Synth(released_synth(&self.synth_c)),
        };
        let synth_idx = (id as usize).checked_sub(LayerId::SynthA as usize);
        LayerClip {
            panel,
            fx: FxParams::capture(&self.fx_chains[id as usize]),
            level: self.layer_levels[id as usize],
            cutoff: synth_idx.map(|i| self.synth_cutoff_morph[i]),
        }
    }

    fn write_layer(&mut self, id: LayerId, clip: &LayerClip) -> Result<(), ClipboardError> {
        if clip.section() != Section::of(id) {
            return Err(ClipboardError::Mismatch);
        }
        // Run options are not program state: the pasted layer takes over the destination's.
        let organ = |src: &OrganLayer, dst: &mut Box<OrganLayer>| {
            let mut new = Box::new(src.clone());
            new.exchange_run_switches(dst);
            new.swap_engine_owned(dst);
            *dst = new;
        };
        let piano = |src: &PianoLayer, dst: &mut Box<PianoLayer>| {
            let mut new = Box::new(src.clone());
            new.keep_run_switches(dst);
            new.swap_engine_owned(dst);
            *dst = new;
        };
        let synth = |src: &SynthLayer, dst: &mut Box<SynthLayer>| {
            let mut new = Box::new(src.clone());
            new.keep_run_switches(dst);
            *dst = new;
        };
        match (&clip.panel, id) {
            (LayerPanel::Organ(l), LayerId::OrganA) => organ(l, &mut self.organ_a),
            (LayerPanel::Organ(l), LayerId::OrganB) => organ(l, &mut self.organ_b),
            (LayerPanel::Piano(l), LayerId::PianoA) => piano(l, &mut self.piano_a),
            (LayerPanel::Piano(l), LayerId::PianoB) => piano(l, &mut self.piano_b),
            (LayerPanel::Synth(l), LayerId::SynthA) => synth(l, &mut self.synth_a),
            (LayerPanel::Synth(l), LayerId::SynthB) => synth(l, &mut self.synth_b),
            (LayerPanel::Synth(l), LayerId::SynthC) => synth(l, &mut self.synth_c),
            _ => return Err(ClipboardError::Mismatch),
        }
        self.set_global_settings(self.settings);
        clip.fx.apply(&mut self.fx_chains[id as usize]);
        self.layer_levels[id as usize] = clip.level;
        if let (Some(i), Some(c)) = (
            (id as usize).checked_sub(LayerId::SynthA as usize),
            clip.cutoff,
        ) {
            self.synth_cutoff_morph[i] = c;
        }
        Ok(())
    }

    /// COPY a layer.
    pub fn copy_layer(&mut self, id: LayerId) {
        self.clipboard = Some(Clip::Layer(self.capture_layer(id)));
    }

    /// COPY an effect chain (the FX of layer `id`).
    pub fn copy_fx(&mut self, id: LayerId) {
        self.clipboard = Some(Clip::Fx(FxParams::capture(&self.fx_chains[id as usize])));
    }

    /// COPY a morph source.
    pub fn copy_morph(&mut self, source: MorphSource) {
        self.clipboard = Some(Clip::Morph(self.capture_morph(source)));
    }

    /// COPY the current program.
    pub fn copy_program(&mut self) {
        self.clipboard = Some(Clip::Program(self.capture_state()));
    }

    /// PASTE a copied layer into `id` (same section only). Undoable.
    pub fn paste_layer(&mut self, id: LayerId) -> Result<(), ClipboardError> {
        let Some(Clip::Layer(clip)) = self.clipboard.clone() else {
            return Err(self.paste_error());
        };
        if clip.section() != Section::of(id) {
            return Err(ClipboardError::Mismatch);
        }
        self.begin_undoable(UndoOp::CopyPaste);
        self.write_layer(id, &clip)
    }

    /// PASTE a copied effect chain into the FX of layer `id`. Undoable.
    pub fn paste_fx(&mut self, id: LayerId) -> Result<(), ClipboardError> {
        let Some(Clip::Fx(params)) = self.clipboard.clone() else {
            return Err(self.paste_error());
        };
        self.begin_undoable(UndoOp::CopyPaste);
        params.apply(&mut self.fx_chains[id as usize]);
        Ok(())
    }

    /// PASTE a copied morph into `target`. Undoable.
    pub fn paste_morph(&mut self, target: MorphSource) -> Result<(), ClipboardError> {
        let Some(Clip::Morph(clip)) = self.clipboard.clone() else {
            return Err(self.paste_error());
        };
        self.apply_morph_clip(&clip, target);
        Ok(())
    }

    /// PASTE a copied program over the current one. Undoable.
    pub fn paste_program(&mut self) -> Result<(), ClipboardError> {
        let Some(Clip::Program(state)) = self.clipboard.clone() else {
            return Err(self.paste_error());
        };
        self.begin_undoable(UndoOp::CopyPaste);
        self.apply_state(state);
        Ok(())
    }

    /// SWAP two layers of the same section (layer, FX parameters, level). Undoable.
    pub fn swap_layers(&mut self, a: LayerId, b: LayerId) -> Result<(), ClipboardError> {
        if Section::of(a) != Section::of(b) {
            return Err(ClipboardError::Mismatch);
        }
        let (ca, cb) = (self.capture_layer(a), self.capture_layer(b));
        self.begin_undoable(UndoOp::CopyPaste);
        self.write_layer(a, &cb)?;
        self.write_layer(b, &ca)
    }

    fn paste_error(&self) -> ClipboardError {
        if self.clipboard.is_none() {
            ClipboardError::Empty
        } else {
            ClipboardError::Mismatch
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_copy_paste_within_section_and_undo() {
        let mut e = Stage4Engine::new(48_000.0);
        assert_eq!(e.paste_layer(LayerId::SynthB), Err(ClipboardError::Empty));
        e.synth_a.cutoff_hz = 4321.0;
        e.fx_chains[4].delay_mix = 0.8;
        e.layer_levels[4].base = 0.42;
        e.synth_cutoff_morph[0].delta_wheel = 0.3;
        e.copy_layer(LayerId::SynthA);
        e.paste_layer(LayerId::SynthC).unwrap();
        assert_eq!(e.synth_c.cutoff_hz, 4321.0);
        assert_eq!(e.fx_chains[6].delay_mix, 0.8);
        assert_eq!(e.layer_levels[6].base, 0.42);
        assert_eq!(e.synth_cutoff_morph[2].delta_wheel, 0.3);
        assert_eq!(e.undo(), Some(UndoOp::CopyPaste));
        assert_ne!(e.synth_c.cutoff_hz, 4321.0);
    }

    #[test]
    fn a_copied_synth_layer_carries_no_latched_kb_hold_note() {
        let mut e = Stage4Engine::new(48_000.0);
        e.synth_a.perf.kb_hold = true;
        e.synth_a.note_on(60, 100);
        e.synth_a.note_off(60);
        assert_eq!(e.synth_a.gated_voices(), 1);
        e.copy_layer(LayerId::SynthA);
        e.paste_layer(LayerId::SynthB).unwrap();
        assert_eq!(e.synth_b.gated_voices(), 0);
        assert_eq!(e.synth_a.gated_voices(), 1, "the source keeps sounding");
    }

    #[test]
    fn a_copied_piano_layer_carries_no_ringing_top_note() {
        let mut e = Stage4Engine::new(48_000.0);
        e.piano_a
            .set_sound(Some(crate::piano::top_keys::tests::top_sound()));
        e.piano_a.note_on(96, 100);
        e.piano_a.note_off(96);
        e.copy_layer(LayerId::PianoA);
        e.paste_layer(LayerId::PianoB).unwrap();
        assert_eq!(e.piano_b.ringing_voices(96), 0);
        assert!(
            e.piano_a.ringing_voices(96) > 0,
            "the source keeps sounding"
        );
    }

    #[test]
    fn layer_paste_across_sections_is_refused() {
        let mut e = Stage4Engine::new(48_000.0);
        e.copy_layer(LayerId::OrganA);
        assert_eq!(
            e.paste_layer(LayerId::PianoA),
            Err(ClipboardError::Mismatch)
        );
        assert_eq!(e.paste_fx(LayerId::PianoA), Err(ClipboardError::Mismatch));
        assert_eq!(e.undo_available(), None);
    }

    #[test]
    fn swap_exchanges_two_layers_and_refuses_cross_section() {
        let mut e = Stage4Engine::new(48_000.0);
        e.synth_a.cutoff_hz = 1000.0;
        e.synth_b.cutoff_hz = 2000.0;
        e.layer_levels[4].base = 0.1;
        e.layer_levels[5].base = 0.9;
        e.swap_layers(LayerId::SynthA, LayerId::SynthB).unwrap();
        assert_eq!(e.synth_a.cutoff_hz, 2000.0);
        assert_eq!(e.synth_b.cutoff_hz, 1000.0);
        assert_eq!((e.layer_levels[4].base, e.layer_levels[5].base), (0.9, 0.1));
        assert_eq!(
            e.swap_layers(LayerId::SynthA, LayerId::PianoA),
            Err(ClipboardError::Mismatch)
        );
    }

    #[test]
    fn fx_morph_and_program_copy_paste() {
        let mut e = Stage4Engine::new(48_000.0);
        e.fx_chains[0].reverb_mix = 0.95;
        e.copy_fx(LayerId::OrganA);
        e.paste_fx(LayerId::SynthC).unwrap();
        assert_eq!(e.fx_chains[6].reverb_mix, 0.95);

        e.layer_levels[1].delta_pedal = 0.5;
        e.copy_morph(MorphSource::ControlPedal);
        e.paste_morph(MorphSource::ModWheel).unwrap();
        assert_eq!(e.layer_levels[1].delta_wheel, 0.5);
        assert_eq!(e.paste_fx(LayerId::OrganA), Err(ClipboardError::Mismatch));

        e.set_transpose(4);
        e.copy_program();
        e.set_transpose(-1);
        e.paste_program().unwrap();
        assert_eq!(e.transpose(), 4);
    }
}
