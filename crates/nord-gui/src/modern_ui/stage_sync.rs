//! Keeps the values of the stage panel and of the EDITOR view the same.
//!
//! Layer A lives in `Stage4PanelState` for both. Organ B, the Piano buttons and Synth B / C have a
//! copy in each view (`ModernUiState` here, `organ_ui` / `piano_ui` / `synth_ui` there). A program
//! load, the host and the EDITOR write the first, so the stage panel takes it over before it is
//! drawn and gives its edits back afterwards.
//!
//! Not covered: the LFO, arpeggiator, vibrato and modulation envelope values, for which the two
//! views use different scales.

use super::layer_views::{OrganView, PianoView};
use super::state::ModernUiState;
use crate::panel::ui_state::{
    filter_type_of, Legacy, OrganPerc, SynthLayerUi, SynthUi, FILTER_TYPES,
};
use crate::panel::Stage4PanelState;
use nord_core::piano::{PianoCategory, PianoTimbre, VelocityTouch};

/// The Piano values the stage panel sets for both layers at once.
type PianoShared = (PianoCategory, PianoTimbre, VelocityTouch);

fn piano_shared(s: &Stage4PanelState) -> PianoShared {
    (s.piano_cat, s.piano_timbre, s.piano_touch)
}

/// Before the stage panel is drawn. The result goes to [`from_stage`].
pub(super) fn to_stage(s: &mut Stage4PanelState, m: &ModernUiState) -> PianoShared {
    let v = m.organ_view_b;
    s.organ_ui.drawbars_b = v.drawbars;
    s.organ_ui.vib_on_b = v.scanner_on;
    s.organ_ui.vib_type_b = v.scanner_mode;
    s.organ_ui.perc_b = OrganPerc {
        on: v.perc_on,
        soft: v.perc_soft,
        fast: v.perc_fast,
        third: v.perc_third,
    };
    s.organ_ui.octave_b = v.octave;
    s.organ_ui.model_b = v.model;
    s.organ_ui.b3_bass_b = v.b3_bass;

    for (i, v) in [PianoView::from_state(s, m), m.piano_view_b]
        .into_iter()
        .enumerate()
    {
        s.piano_ui.octave[i] = v.octave;
        s.piano_ui.soft_release[i] = v.soft_release;
        s.piano_ui.dyn_comp[i] = v.dyn_comp;
        s.piano_ui.unison[i] = v.unison;
    }

    sync_synth_a(s);
    for (v, l) in m.synth_view.iter().zip(&mut s.synth_ui.layers[1..]) {
        l.set_osc_mode(v.osc_mode);
        (l.cutoff_hz, l.resonance) = (v.cutoff, v.resonance);
        (l.amp_env.attack, l.amp_env.decay, l.amp_env.release) = (v.attack, v.decay, v.release);
        l.drive = SynthUi::drive_step(v.drive);
        // `LP+HP` has no engine model, so no value in the EDITOR.
        if model_of(l).is_some_and(|model| model != v.filter_model) {
            l.filter_type = filter_type_of(v.filter_model);
        }
    }
    piano_shared(s)
}

/// After the stage panel was drawn: its edits go to the EDITOR view.
pub(super) fn from_stage(s: &mut Stage4PanelState, m: &mut ModernUiState, before: PianoShared) {
    m.organ_view_b = OrganView {
        drawbars: s.organ_ui.drawbars_b,
        scanner_on: s.organ_ui.vib_on_b,
        scanner_mode: s.organ_ui.vib_type_b,
        perc_on: s.organ_ui.perc_b.on,
        perc_soft: s.organ_ui.perc_b.soft,
        perc_fast: s.organ_ui.perc_b.fast,
        perc_third: s.organ_ui.perc_b.third,
        octave: s.organ_ui.octave_b,
        model: s.organ_ui.model_b,
        b3_bass: s.organ_ui.b3_bass_b,
    };

    let p = &s.piano_ui;
    m.piano_soft_rel = p.soft_release[0];
    m.piano_dyn_comp = p.dyn_comp[0];
    m.piano_unison = p.unison[0];
    let b = &mut m.piano_view_b;
    (b.octave, b.soft_release) = (p.octave[1], p.soft_release[1]);
    (b.dyn_comp, b.unison) = (p.dyn_comp[1], p.unison[1]);
    s.piano_octave = s.piano_ui.octave[0];
    let after = piano_shared(s);
    if after.0 != before.0 {
        b.category = after.0;
    }
    if after.1 != before.1 {
        b.timbre = after.1;
    }
    if after.2 != before.2 {
        b.touch = after.2;
    }

    sync_synth_a(s);
    for (v, l) in m.synth_view.iter_mut().zip(&s.synth_ui.layers[1..]) {
        v.osc_mode = l.osc_mode();
        (v.cutoff, v.resonance) = (l.cutoff_hz, l.resonance);
        (v.attack, v.decay, v.release) = (l.amp_env.attack, l.amp_env.decay, l.amp_env.release);
        // The EDITOR knob is continuous: it moves only when the step changed.
        if SynthUi::drive_step(v.drive) != l.drive {
            v.drive = l.drive_value();
        }
        if let Some(model) = model_of(l) {
            v.filter_model = model;
        }
    }
}

fn model_of(l: &SynthLayerUi) -> Option<nord_core::synth::FilterModel> {
    FILTER_TYPES[usize::from(l.filter_type) % FILTER_TYPES.len()].model
}

/// Layer A: the `synth_*` fields of the panel state and layer 0 of the Synth bay.
fn sync_synth_a(s: &mut Stage4PanelState) {
    let out = s.synth_ui.sync_legacy(Legacy {
        osc_mode: s.synth_osc_mode,
        waveform: s.synth_waveform,
        filter_model: s.synth_filter_model,
        cutoff: s.synth_cutoff,
        resonance: s.synth_resonance,
        drive: s.synth_drive,
        attack: s.synth_attack,
        decay: s.synth_decay,
        release: s.synth_release,
        octave: s.synth_octave,
    });
    s.synth_osc_mode = out.osc_mode;
    s.synth_waveform = out.waveform;
    s.synth_filter_model = out.filter_model;
    s.synth_cutoff = out.cutoff;
    s.synth_resonance = out.resonance;
    s.synth_drive = out.drive;
    s.synth_attack = out.attack;
    s.synth_decay = out.decay;
    s.synth_release = out.release;
    s.synth_octave = out.octave;
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::organ::OrganModel;

    fn both() -> (Stage4PanelState, ModernUiState) {
        (Stage4PanelState::default(), ModernUiState::new(true))
    }

    #[test]
    fn drawing_the_stage_panel_without_an_edit_changes_nothing() {
        let (mut s, mut m) = both();
        m.synth_view[0].drive = 0.4;
        m.synth_view[1].cutoff = 777.0;
        m.organ_view_b.octave = -1;
        m.piano_view_b.dyn_comp = 3;
        m.piano_view_b.category = PianoCategory::Clav;
        let before = (m.organ_view_b, m.piano_view_b, m.synth_view);
        let panel = (
            s.synth_cutoff,
            s.synth_osc_mode,
            s.synth_waveform,
            s.piano_octave,
        );
        for _ in 0..3 {
            let shared = to_stage(&mut s, &m);
            from_stage(&mut s, &mut m, shared);
        }
        assert_eq!((m.organ_view_b, m.piano_view_b, m.synth_view), before);
        let now = (
            s.synth_cutoff,
            s.synth_osc_mode,
            s.synth_waveform,
            s.piano_octave,
        );
        assert_eq!(now, panel);
    }

    #[test]
    fn values_of_the_editor_show_on_the_stage_panel() {
        let (mut s, mut m) = both();
        m.organ_view_b.model = OrganModel::Vox;
        m.synth_view[0].cutoff = 500.0;
        m.piano_unison = 2;
        to_stage(&mut s, &m);
        assert_eq!(s.organ_ui.model_b, OrganModel::Vox);
        assert_eq!(s.synth_ui.layers[1].cutoff_hz, 500.0);
        assert_eq!(s.piano_ui.unison, [2, 0]);
    }

    #[test]
    fn edits_on_the_stage_panel_show_in_the_editor() {
        let (mut s, mut m) = both();
        let shared = to_stage(&mut s, &m);
        s.organ_ui.drawbars_b[2] = 3;
        s.synth_ui.layers[2].resonance = 0.9;
        s.synth_ui.layers[0].amp_env.attack = 0.5;
        s.piano_ui.soft_release[1] = false;
        s.piano_touch = VelocityTouch::Heavy;
        from_stage(&mut s, &mut m, shared);
        assert_eq!(m.organ_view_b.drawbars[2], 3);
        assert_eq!(m.synth_view[1].resonance, 0.9);
        assert_eq!(s.synth_attack, 0.5);
        assert!(!m.piano_view_b.soft_release);
        assert_eq!(m.piano_view_b.touch, VelocityTouch::Heavy);
    }
}
