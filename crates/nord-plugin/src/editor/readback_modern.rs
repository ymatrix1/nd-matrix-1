//! Read-back for what only the Modern UI keeps (`ModernUiState`), next to `readback.rs`.
//!
//! GUI thread only, atomic loads, like the panel read-back.

use super::index::ParamIndex;
use super::readback::osc_mode;
use crate::synth_tone_params::{filter_model_from_index, filter_model_index};
use nord_core::cbin::SynthLayerDecoded;
use nord_core::synth::{FilterModel, PATTERN_MAX_STEPS};
use nord_gui::modern_ui::synth_arp::SynthArp;
use nord_gui::modern_ui::synth_env::SynthEnv;
use nord_gui::modern_ui::synth_filter::SynthFilter;
use nord_gui::modern_ui::synth_voice::SynthVoiceView;
use nord_gui::panel::Stage4PanelState;

/// Host values of the controls only the modern GUI keeps (TRANSP, LAYER SCENE, SPLIT): without
/// this a project load or automation moves the sound but not the chips, and the next click
/// writes from the stale value (transpose restored to +5 would step to +1).
pub fn sync_modern_from_params(
    idx: &ParamIndex,
    modern: &mut nord_gui::modern_ui::ModernUiState,
    s: &mut Stage4PanelState,
) {
    if let Some(v) = idx.shown("prog_transpose") {
        modern.transpose = (v.round() as i32).clamp(-6, 6) as i8;
    }
    if let Some(v) = idx.shown("outx_trim_1") {
        modern.output_trim_db = v;
    }
    if let Some(v) = idx.shown("layer_scene_ii") {
        modern.scene_ii = v >= 0.5;
    }
    super::readback_split::sync_split(idx, s);
    // Scanner of Organ A: on/off follows the host; the mode follows any non-Off value and is
    // kept across an off/on toggle.
    if let Some(v) = idx.shown("organx_scanner_1") {
        let mode = crate::organ_params::scanner_from_index(v.round() as i32);
        s.scanner_on = mode != nord_core::organ::ScannerMode::Off;
        if s.scanner_on {
            s.scanner_mode = mode;
        }
    }
    sync_synth_layer_modes(idx, modern, s);
    sync_synth_layer_knobs(idx, modern);
    sync_organ_chips(idx, modern, s);
    super::readback_organ::sync_organ_from_params(idx, modern, s);
    sync_strip_chips(idx, modern, s);
    sync_synth_chips(idx, modern);
    sync_extern(idx, s);
    sync_zones_and_aux(idx, modern);
    sync_synth_tone(idx, modern, s);
    if let Some(v) = idx.shown("master_bpm") {
        modern.bpm = v;
    }
    sync_arp_patterns(idx, modern);
}

/// Writes `id`'s host value into `slot` as a switch.
fn flag_from(idx: &ParamIndex, id: &str, slot: &mut bool) {
    if let Some(v) = idx.shown(id) {
        *slot = v >= 0.5;
    }
}

/// B3 Bass, octave, rotary Close, drawbar Live and poly percussion.
fn sync_organ_chips(
    idx: &ParamIndex,
    modern: &mut nord_gui::modern_ui::ModernUiState,
    s: &mut Stage4PanelState,
) {
    flag_from(idx, "organx_b3_bass_1", &mut s.organ_ui.b3_bass);
    flag_from(idx, "organx_b3_bass_2", &mut modern.organ_view_b.b3_bass);
    for (slot, id) in [
        (&mut s.organ_octave, "organx_octave_1"),
        (&mut modern.organ_view_b.octave, "organx_octave_2"),
    ] {
        if let Some(v) = idx.shown(id) {
            *slot = v.round() as i8;
        }
    }
    flag_from(idx, "organx_close_mic", &mut s.organ_ui.close_mic);
    flag_from(idx, "organz_drawbar_live_1", &mut s.organ_ui.drawbar_live);
    // the live positions too: the bay writes all nine back when one bar moves
    for (n, bar) in (1u8..).zip(&mut s.organ_ui.live_bars) {
        if let Some(v) = idx.shown(&format!("organz_live{n}_1")) {
            *bar = v.round() as u8;
        }
    }
    flag_from(idx, "organz_poly_perc_1", &mut s.organ_ui.perc_poly);
}

/// Sus / PB of the three sections and the bend range of the Synth layers. `ped_*` counts all seven
/// layers: Organ 1..2, Piano 3..4, Synth 5..7.
fn sync_strip_chips(
    idx: &ParamIndex,
    modern: &mut nord_gui::modern_ui::ModernUiState,
    s: &mut Stage4PanelState,
) {
    let [organ_sus_a, organ_sus_b] = &mut s.organ_ui.sustped;
    let [organ_pb_a, organ_pb_b] = &mut s.organ_ui.pstick;
    for (slot, id) in [
        (organ_sus_a, "ped_sustped_1"),
        (organ_sus_b, "ped_sustped_2"),
        (organ_pb_a, "ped_pstick_1"),
        (organ_pb_b, "ped_pstick_2"),
        (&mut modern.piano_sus, "ped_sustped_3"),
        (&mut modern.piano_pb, "ped_pstick_3"),
    ] {
        flag_from(idx, id, slot);
    }
    use nord_gui::modern_ui::zones::Section;
    let synth = 5 + modern.kb.focus(Section::Synth).min(2);
    flag_from(idx, &format!("ped_sustped_{synth}"), &mut modern.synth_sus);
    for (n, slot) in (5u8..).zip(&mut s.synth_ui.pstick) {
        flag_from(idx, &format!("ped_pstick_{n}"), slot);
    }
    for (n, range) in (5u8..).zip(&mut s.synth_ui.pstick_range) {
        let ids = [format!("ped_range_inv_{n}"), format!("ped_range_{n}")];
        // as the engine: once the host drives either, both of its values count
        if ids.iter().all(|id| idx.shown(id).is_none()) {
            continue;
        }
        let [inverted, plain] = ids.map(|id| idx.value(&id).map(f32::round));
        match (inverted, plain) {
            (Some(v), _) if v >= 2.0 => *range = -24,
            (Some(v), _) if v >= 1.0 => *range = -12,
            (_, Some(v)) => *range = v as i8,
            _ => {}
        }
    }
}

/// KB ZONE LEDs and Aux KB flags of the seven layers.
fn sync_zones_and_aux(idx: &ParamIndex, modern: &mut nord_gui::modern_ui::ModernUiState) {
    // An empty set is skipped by `load_zones`: a layer a program owns keeps the program's.
    modern.kb.load_zones(std::array::from_fn(|i| {
        idx.shown(&format!("zone_kb_{}", i + 1))
            .map_or(0, |v| v.round() as u8)
    }));
    let enabled = idx.shown("auxkb_enable").map(|v| v >= 0.5);
    let areas = [("auxkb_organ", 2), ("auxkb_piano", 2), ("auxkb_synth", 3)];
    let mut slot = 0;
    for (id, layers) in areas {
        if let (Some(on), Some(mask)) = (enabled, idx.shown(id)) {
            for bit in 0..layers {
                modern
                    .kb
                    .load_aux(slot + bit, on && mask.round() as u8 & (1 << bit) != 0);
            }
        }
        slot += layers;
    }
}

/// Octave, detune, filter model and Mod envelope knobs of the three Synth layers.
fn sync_synth_tone(
    idx: &ParamIndex,
    modern: &mut nord_gui::modern_ui::ModernUiState,
    s: &mut Stage4PanelState,
) {
    let shown = |name: &str, n: u8| idx.shown(&format!("syntht_{name}_{n}"));
    // Layer A lives in the panel state and the Modern UI's tab fields.
    let [b, c] = &mut modern.synth_view;
    let layers = [
        (
            &mut s.synth_octave,
            &mut s.synth_detune,
            &mut s.synth_filter_model,
            &mut modern.mod_atk,
            &mut modern.mod_dec,
        ),
        tone_slots(b),
        tone_slots(c),
    ];
    for (n, (octave, detune, model, attack, decay)) in (1u8..).zip(layers) {
        if let Some(v) = shown("octave", n) {
            *octave = v.round() as i8;
        }
        if let Some(v) = shown("detune", n) {
            *detune = v;
        }
        if let Some(v) = shown("filter_model", n) {
            *model = filter_model_from_index(v.round() as i32);
        }
        if let Some(v) = shown("osc_env_attack", n) {
            *attack = v;
        }
        if let Some(v) = shown("osc_env_decay", n) {
            *decay = v;
        }
    }
    let own = s.loaded_program.as_deref();
    sync_synth_filter(
        idx,
        1,
        &mut modern.synth_filter,
        own.map(|p| &p.synth.layer_a),
    );
    sync_synth_voice(idx, 1, &mut modern.synth_voice);
    sync_synth_env(idx, 1, &mut modern.synth_env);
    sync_synth_arp(idx, 1, &mut modern.synth_arp);
    for (n, view) in (2u8..).zip(&mut modern.synth_view) {
        let layer = own.map(|p| {
            if n == 2 {
                &p.synth.layer_b
            } else {
                &p.synth.layer_c
            }
        });
        sync_synth_filter(idx, n, &mut view.tabs.filter, layer);
        sync_synth_voice(idx, n, &mut view.tabs.voice);
        sync_synth_env(idx, n, &mut view.tabs.env);
        sync_synth_arp(idx, n, &mut view.tabs.arp);
    }
}

type ToneSlots<'a> = (
    &'a mut i8,
    &'a mut f32,
    &'a mut FilterModel,
    &'a mut f32,
    &'a mut f32,
);

fn tone_slots(v: &mut nord_gui::modern_ui::synth_view::SynthView) -> ToneSlots<'_> {
    (
        &mut v.octave,
        &mut v.detune,
        &mut v.filter_model,
        &mut v.tabs.mod_atk,
        &mut v.tabs.mod_dec,
    )
}

/// Filter envelope amount, knobs, velocity and KBD TRK of one layer.
fn sync_synth_filter(
    idx: &ParamIndex,
    n: u8,
    f: &mut SynthFilter,
    own: Option<&SynthLayerDecoded>,
) {
    let shown = |name: &str| idx.shown(&format!("{name}_{n}"));
    let switch = |name: &str| shown(name).map(|v| v.round() as i32);
    // As the sync plays it (`synth_tone_params.rs`): Follow is the program's own setting, a type
    // picked by the host leaves LP+HP and the bypass, and an explicit switch wins over both.
    if let Some(l) = own {
        if switch("syntht_filter_on") == Some(0) {
            f.on = l.filter_on;
        }
        if switch("syntht_filter_lp_hp") == Some(0) {
            f.lp_hp = l.raw.is_some_and(|r| r.filter_type == 3);
        }
    }
    // Without a program any type but LP12 (the LP+HP model) is a pick. With one, a pick is a type
    // other than the program's own, LP12 included. The program's own type turns the filter on only
    // while the host does not drive Filter On: Follow puts the program's bypass back.
    let lp12 = filter_model_index(FilterModel::Lp12);
    let known = |m: &i32| own.is_some() || *m != lp12;
    if let Some(m) = switch("syntht_filter_model").filter(known) {
        let own_model = own.map_or(FilterModel::Lp12, |l| l.filter_model);
        let picked = m != filter_model_index(own_model);
        if picked {
            f.lp_hp = false;
        }
        if picked || switch("syntht_filter_on") != Some(0) {
            f.on = true;
        }
    }
    for (name, slot) in [
        ("syntht_filter_on", &mut f.on),
        ("syntht_filter_lp_hp", &mut f.lp_hp),
    ] {
        match shown(name).map(|v| v.round() as i32) {
            Some(1) => *slot = false,
            Some(2) => *slot = true,
            _ => {}
        }
    }
    if let Some(v) = shown("synthx_filter_env") {
        f.env_amt = v.clamp(0.0, 1.0);
    }
    if let Some(v) = shown("synthx_kb_track") {
        f.kb_track = v.round().clamp(0.0, 3.0) as u8;
    }
    if let Some(v) = shown("syntht_filter_env_velocity") {
        f.velocity = v >= 0.5;
    }
    let times = [
        "syntht_filter_env_attack",
        "syntht_filter_env_decay",
        "syntht_filter_env_release",
    ];
    for (stage, name) in times.into_iter().enumerate() {
        if let Some(sec) = shown(name) {
            f.env_knobs[stage] = SynthFilter::knob_for_secs(stage, sec);
        }
    }
}

/// VOICE, GLIDE and UNISON of one layer.
fn sync_synth_voice(idx: &ParamIndex, n: u8, voice: &mut SynthVoiceView) {
    let shown = |name: &str| idx.shown(&format!("synthx_{name}_{n}"));
    if let Some(v) = shown("voice") {
        voice.mode = v.round().clamp(0.0, 2.0) as u8;
    }
    if let Some(v) = shown("unison") {
        voice.unison = v.round().clamp(0.0, 3.0) as u8;
    }
    if let Some(sec) = shown("glide") {
        voice.glide = SynthVoiceView::glide_knob(sec);
    }
}

/// Mod release and velocity settings of one layer.
fn sync_synth_env(idx: &ParamIndex, n: u8, env: &mut SynthEnv) {
    let shown = |name: &str| idx.shown(&format!("syntht_{name}_{n}"));
    if let Some(v) = shown("osc_env_release") {
        env.mod_rel = v;
    }
    if let Some(v) = shown("osc_env_velocity") {
        env.mod_velocity = v >= 0.5;
    }
    if let Some(v) = shown("amp_velocity") {
        env.amp_velocity = v.round().clamp(0.0, 3.0) as u8;
    }
}

/// Arpeggiator menu values and LFO division of one layer.
fn sync_synth_arp(idx: &ParamIndex, n: u8, arp: &mut SynthArp) {
    let shown = |name: &str| idx.shown(&format!("{name}_{n}"));
    if let Some(v) = shown("syntht_arp_direction") {
        arp.direction = v.round().clamp(0.0, 3.0) as u8;
    }
    if let Some(v) = shown("synthp_zigzag") {
        arp.zigzag = v >= 0.5;
    }
    if let Some(v) = shown("synthp_range_frac") {
        arp.range_extra = v.round().clamp(0.0, 2.0) as u8;
    }
    if let Some(v) = shown("synthm_arp_rate") {
        arp.rate_bpm = v;
    }
    if let Some(v) = shown("synthg_arp_div") {
        arp.division = v.round().clamp(0.0, 9.0) as u8;
    }
    if let Some(v) = shown("synthg_gate_env") {
        arp.gate_env = v;
    }
    if let Some(v) = shown("synthg_pat_on") {
        arp.pattern_on = v >= 0.5;
    }
    if let Some(v) = shown("synthg_hold_excl") {
        arp.hold_exclude = v >= 0.5;
    }
    if let Some(v) = shown("synthg_lfo_div") {
        arp.lfo_division = Some(v.round().clamp(0.0, 9.0) as u8);
    }
}

/// Hold, arpeggiator and LFO chips of every Synth layer.
fn sync_synth_chips(idx: &ParamIndex, modern: &mut nord_gui::modern_ui::ModernUiState) {
    flag_from(idx, "synthg_kb_hold", &mut modern.synth_kb_hold);
    let m = modern;
    let [b, c] = &mut m.synth_view;
    let layers = [
        (
            &mut m.arp_run,
            &mut m.arp_kb_sync,
            &mut m.arp_mst_clk,
            &mut m.arp_range_oct,
            &mut m.lfo_shape_idx,
            &mut m.lfo_dest_idx,
            &mut m.lfo_sync,
        ),
        layer_chips(&mut b.tabs),
        layer_chips(&mut c.tabs),
    ];
    for (n, (run, kb_sync, mst_clk, range, shape, dest, lfo_sync)) in (1u8..).zip(layers) {
        let id = |name: &str| format!("{name}_{n}");
        if let Some(v) = idx.shown(&id("synthm_arp_mode")) {
            *run = v >= 0.5;
        }
        flag_from(idx, &id("synthg_kb_sync"), kb_sync);
        flag_from(idx, &id("synthg_arp_sync"), mst_clk);
        flag_from(idx, &id("synthg_lfo_sync"), lfo_sync);
        if let Some(v) = idx.shown(&id("synthm_arp_range")) {
            *range = v.round() as u8;
        }
        if let Some(v) = idx.shown(&id("synthm_lfo_shape")) {
            *shape = v.round() as usize;
        }
        if let Some(v) = idx.shown(&id("synthm_lfo_dest")) {
            *dest = v.round() as usize;
        }
    }
}

/// EXTERN and the Extern dials (CC VAL 1, CC VAL 2, PROGRAM) of every Synth layer.
fn sync_extern(idx: &ParamIndex, s: &mut Stage4PanelState) {
    for (n, layer) in (1u8..).zip(&mut s.synth_ui.layers) {
        if let Some(v) = idx.shown_of("midix_xon", Some(n)) {
            layer.extern_on = v >= 0.5;
        }
        for (slot, family) in ["midix_cv1", "midix_cv2", "midix_prg"].iter().enumerate() {
            if let Some(v) = idx.shown_of(family, Some(n)) {
                layer.extern_vals[slot] = v.round().clamp(0.0, 127.0) as u8;
            }
        }
    }
}

type SynthChips<'a> = (
    &'a mut bool,
    &'a mut bool,
    &'a mut bool,
    &'a mut u8,
    &'a mut usize,
    &'a mut usize,
    &'a mut bool,
);

fn layer_chips(t: &mut nord_gui::modern_ui::synth_tabs::SynthTabs) -> SynthChips<'_> {
    (
        &mut t.arp_run,
        &mut t.arp_kb_sync,
        &mut t.arp_mst_clk,
        &mut t.arp_range_oct,
        &mut t.lfo_shape_idx,
        &mut t.lfo_dest_idx,
        &mut t.lfo_sync,
    )
}

/// The PRESET dial and the step grid of every Synth layer follow the host, so automation and a
/// restored project show what plays.
fn sync_arp_patterns(idx: &ParamIndex, modern: &mut nord_gui::modern_ui::ModernUiState) {
    let [b, c] = &mut modern.synth_view;
    let views = [
        &mut modern.arp_pattern,
        &mut b.tabs.arp_pattern,
        &mut c.tabs.arp_pattern,
    ];
    for (n, view) in (1u8..).zip(views) {
        let shown = |name: &str| idx.shown(&format!("{name}_{n}"));
        if let Some(v) = shown("synthg_pat_preset") {
            view.preset = v.round() as u8;
        }
        if let Some(v) = shown("synthp_pat_custom") {
            view.edited = v >= 0.5 && view.preset > 0;
        }
        if let Some(v) = shown("synthp_pat_len") {
            view.custom.len = v.round() as u8;
        }
        for k in 0..PATTERN_MAX_STEPS {
            let step = k + 1;
            if let Some(v) = shown(&format!("synthp_step_gate_{step}")) {
                view.custom.gate[k] = v.round() as u8;
            }
            if let Some(v) = shown(&format!("synthp_step_tie_{step}")) {
                view.custom.tie[k] = v >= 0.5 && view.custom.gate[k] > 0;
            }
        }
    }
}

/// The host has one filter and envelope for all three Synth layers (`sync_synth`), so the B and C
/// views show them like layer A does. While a loaded program owns a control (`shown` is `None`)
/// they keep the program's per-layer value.
fn sync_synth_layer_knobs(idx: &ParamIndex, modern: &mut nord_gui::modern_ui::ModernUiState) {
    for v in &mut modern.synth_view {
        for (slot, id) in [
            (&mut v.cutoff, "synth_filter_cutoff"),
            (&mut v.resonance, "synth_filter_resonance"),
            (&mut v.drive, "synth_filter_drive"),
            (&mut v.attack, "synth_attack"),
            (&mut v.decay, "synth_decay"),
            (&mut v.release, "synth_release"),
        ] {
            if let Some(value) = idx.shown(id) {
                *slot = value;
            }
        }
    }
}

/// Synth B and C views and panel layers follow their mode parameter, or the shared one when it is
/// on Follow. A layer whose mode a loaded program owns keeps the program's.
fn sync_synth_layer_modes(
    idx: &ParamIndex,
    modern: &mut nord_gui::modern_ui::ModernUiState,
    s: &mut Stage4PanelState,
) {
    for (layer, id) in [(1, "synth_b_osc_mode"), (2, "synth_c_osc_mode")] {
        let Some(own) = idx.value(id) else { continue };
        let shown = match own.round() as i32 {
            0 => idx.shown("synth_osc_mode"),
            _ => idx.shown(id).map(|v| v - 1.0),
        };
        if let Some(v) = shown {
            let mode = osc_mode(v.round() as i32);
            modern.synth_view[layer - 1].osc_mode = mode;
            s.synth_ui.layers[layer].set_osc_mode(mode);
        }
    }
}

#[cfg(test)]
mod modern_sync_tests {
    use super::*;
    use crate::params::Stage4Params;
    use crate::program_hold::Group;
    use nih_plug::prelude::{IntParam, IntRange};
    use nord_core::synth::SynthOscMode;

    #[test]
    fn synth_b_and_c_views_follow_their_mode_parameters() {
        let int = |v, max| IntParam::new("t", v, IntRange::Linear { min: 0, max });
        let p = std::sync::Arc::new(Stage4Params {
            synth_osc_mode: int(2, 3),
            synth_b_osc_mode: int(4, 4),
            ..Stage4Params::default()
        });
        p.program_hold.bind(&p);
        let idx = ParamIndex::new(&*p).with_program_hold(std::sync::Arc::clone(&p));
        let mut modern = nord_gui::modern_ui::ModernUiState::new(true);
        let mut s = Stage4PanelState::default();
        let views = |m: &nord_gui::modern_ui::ModernUiState| m.synth_view.map(|v| v.osc_mode);

        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(views(&modern), [SynthOscMode::Sample, SynthOscMode::Fm]);
        assert_eq!(s.synth_ui.layers[1].osc_mode(), SynthOscMode::Sample);
        assert_eq!(s.synth_ui.layers[2].osc_mode(), SynthOscMode::Fm);

        p.program_hold.hold(Group::PROGRAM);
        modern.synth_view[0].osc_mode = SynthOscMode::Wavetable;
        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(views(&modern)[0], SynthOscMode::Wavetable, "the program's");
        idx.arm("synth_b_osc_mode");
        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(views(&modern)[0], SynthOscMode::Sample);
    }

    #[test]
    fn arp_patterns_follow_the_host_on_every_layer() {
        let mut p = Stage4Params::default();
        p.synth_gate.layers[1].pattern_preset =
            IntParam::new("p", 7, IntRange::Linear { min: 0, max: 28 });
        p.synth_pattern.layers[2].steps[3].gate =
            IntParam::new("g", 8, IntRange::Linear { min: 0, max: 8 });
        p.synth_pattern.layers[2].steps[3].tie = nih_plug::prelude::BoolParam::new("t", true);
        let p = std::sync::Arc::new(p);
        let idx = ParamIndex::new(&*p);
        let mut modern = nord_gui::modern_ui::ModernUiState::new(true);
        let mut s = Stage4PanelState::default();

        sync_modern_from_params(&idx, &mut modern, &mut s);
        let [b, c] = modern.synth_view.map(|v| v.tabs.arp_pattern);
        assert_eq!(modern.arp_pattern.dial_value(), 0);
        assert_eq!(b.dial_value(), 7);
        assert_eq!(c.step_code(3), "Q");
        assert_eq!(c.step_code(2), "E");
    }

    fn knobs(v: &nord_gui::modern_ui::synth_view::SynthView) -> [f32; 6] {
        [v.cutoff, v.resonance, v.drive, v.attack, v.decay, v.release]
    }

    #[test]
    fn synth_b_and_c_show_the_shared_filter_and_envelope() {
        let p = std::sync::Arc::new(Stage4Params::default());
        p.program_hold.bind(&p);
        let idx = ParamIndex::new(&*p).with_program_hold(std::sync::Arc::clone(&p));
        let mut modern = nord_gui::modern_ui::ModernUiState::new(true);
        let mut s = Stage4PanelState::default();
        let shared = [
            "synth_filter_cutoff",
            "synth_filter_resonance",
            "synth_filter_drive",
            "synth_attack",
            "synth_decay",
            "synth_release",
        ]
        .map(|id| idx.plain(id).unwrap());

        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(knobs(&modern.synth_view[0]), shared, "B");
        assert_eq!(knobs(&modern.synth_view[1]), shared, "C");

        // A loaded program owns the Synth group: B and C keep the program's values.
        p.program_hold.hold(Group::PROGRAM);
        modern.synth_view[0].cutoff = 500.0;
        modern.synth_view[1].release = 1.5;
        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(modern.synth_view[0].cutoff, 500.0);
        assert_eq!(modern.synth_view[1].release, 1.5);

        // An edit hands only that control to the host (TD-21): the engine writes the shared
        // cutoff to every layer, and the rest stays the program's.
        idx.arm("synth_filter_cutoff");
        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(modern.synth_view[0].cutoff, shared[0]);
        assert_eq!(modern.synth_view[1].cutoff, shared[0]);
        assert_eq!(modern.synth_view[1].release, 1.5);
    }

    #[test]
    fn chips_and_tempo_follow_their_parameters() {
        let flag = || nih_plug::prelude::BoolParam::new("t", true);
        let int = |v| IntParam::new("t", v, IntRange::Linear { min: -24, max: 24 });
        let mut p = Stage4Params::default();
        p.synth_gate.kb_hold = flag();
        p.synth_gate.layers[1].lfo_sync = flag();
        p.synth_mod.layers[1].arp_range = int(3);
        p.synth_mod.layers[0].arp_mode = int(2);
        p.synth_mod.layers[2].lfo_shape = int(2);
        p.master_bpm = nih_plug::prelude::FloatParam::new(
            "b",
            96.0,
            nih_plug::prelude::FloatRange::Linear {
                min: 20.0,
                max: 300.0,
            },
        );
        let p = std::sync::Arc::new(p);
        let idx = ParamIndex::new(&*p);
        let mut modern = nord_gui::modern_ui::ModernUiState::new(true);
        let mut s = Stage4PanelState::default();
        s.organ_ui.close_mic = true;
        s.organ_octave = 1;

        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(modern.bpm, 96.0);
        assert!(modern.synth_kb_hold && modern.arp_run);
        assert!(modern.synth_view[0].tabs.lfo_sync);
        assert_eq!(modern.synth_view[0].tabs.arp_range_oct, 3);
        assert_eq!(modern.synth_view[1].tabs.lfo_shape_idx, 2);
        // Host defaults (all off) win over what the panel showed.
        assert!(!s.organ_ui.close_mic && !modern.arp_mst_clk);
        assert_eq!(s.organ_octave, 0);
    }

    #[test]
    fn modern_only_controls_follow_the_host_defaults() {
        let p = Stage4Params::default();
        let idx = ParamIndex::new(&p);
        let mut modern = nord_gui::modern_ui::ModernUiState::new(true);
        let mut s = Stage4PanelState::default();
        modern.transpose = 4;
        modern.scene_ii = true;
        s.split_active = true;
        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(modern.transpose, 0);
        assert!(!modern.scene_ii);
        assert!(!s.split_active);
    }

    #[test]
    fn live_drawbar_positions_follow_the_host() {
        let mut p = Stage4Params::default();
        p.organ_live.layers[0].live3 = IntParam::new("l", 2, IntRange::Linear { min: 0, max: 8 });
        let p = std::sync::Arc::new(p);
        let idx = ParamIndex::new(&*p);
        let mut modern = nord_gui::modern_ui::ModernUiState::new(true);
        let mut s = Stage4PanelState::default();
        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(s.organ_ui.live_bars[2], 2);
    }

    #[test]
    fn zones_aux_and_synth_tone_follow_the_host() {
        let mut p = Stage4Params::default();
        let int = |v, min, max| IntParam::new("t", v, IntRange::Linear { min, max });
        p.zones.layers[5].zones = int(0b0011, 1, 15);
        p.aux_kb.enable = nih_plug::prelude::BoolParam::new("e", true);
        p.aux_kb.synth = int(0b010, 0, 7);
        p.synth_tone.layers[0].octave = int(1, -3, 3);
        p.synth_tone.layers[1].filter_model = int(4, 0, 4);
        let p = std::sync::Arc::new(p);
        let idx = ParamIndex::new(&*p);
        let mut modern = nord_gui::modern_ui::ModernUiState::new(true);
        let mut s = Stage4PanelState::default();
        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(modern.kb.zones_of(5), 0b0011);
        assert_eq!(modern.kb.zones_of(4), 0b1111);
        assert!(modern.kb.aux_of(5) && !modern.kb.aux_of(4));
        assert_eq!(s.synth_octave, 1);
        assert_eq!(
            modern.synth_view[0].filter_model,
            nord_core::synth::FilterModel::HighPass
        );
    }

    #[test]
    fn a_driven_bend_range_reads_both_host_values() {
        let mut p = Stage4Params::default();
        p.pedals.layers[4].range = IntParam::new("r", 7, IntRange::Linear { min: 1, max: 12 });
        let p = std::sync::Arc::new(p);
        p.program_hold.bind(&p);
        let idx = ParamIndex::new(&*p).with_program_hold(std::sync::Arc::clone(&p));
        p.program_hold.hold(Group::PROGRAM);
        let mut modern = nord_gui::modern_ui::ModernUiState::new(true);
        let mut s = Stage4PanelState::default();
        s.synth_ui.pstick_range[0] = -12;
        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(s.synth_ui.pstick_range[0], -12, "the program's");
        idx.arm("ped_range_inv_5");
        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert_eq!(s.synth_ui.pstick_range[0], 7);
    }

    #[test]
    fn organ_b_and_synth_c_pedal_routing_follow_the_host() {
        let mut p = Stage4Params::default();
        p.pedals.layers[1].sustped = nih_plug::prelude::BoolParam::new("s", true);
        p.pedals.layers[6].pstick = nih_plug::prelude::BoolParam::new("p", false);
        let p = std::sync::Arc::new(p);
        let idx = ParamIndex::new(&*p);
        let mut modern = nord_gui::modern_ui::ModernUiState::new(true);
        let mut s = Stage4PanelState::default();
        s.synth_ui.pstick[2] = true;
        sync_modern_from_params(&idx, &mut modern, &mut s);
        assert!(s.organ_ui.sustped[1]);
        assert!(!s.synth_ui.pstick[2]);
    }

    #[test]
    fn a_host_picked_type_leaves_lp_hp_in_the_view() {
        let p = Stage4Params::default();
        let idx = ParamIndex::new(&p);
        idx.note_written("syntht_filter_model_1", 4.0);
        let mut f = SynthFilter {
            on: false,
            lp_hp: true,
            ..SynthFilter::default()
        };
        sync_synth_filter(&idx, 1, &mut f, None);
        assert!(f.on && !f.lp_hp);
    }

    #[test]
    fn a_host_picked_lp12_lights_filter_on_over_a_bypassed_program() {
        let p = Stage4Params::default();
        let idx = ParamIndex::new(&p);
        let lp12 = filter_model_index(FilterModel::Lp12);
        idx.note_written("syntht_filter_model_1", lp12 as f32);
        idx.note_written("syntht_filter_on_1", 0.0);
        idx.note_written("syntht_filter_lp_hp_1", 0.0);
        let own = SynthLayerDecoded {
            filter_model: FilterModel::Lp24,
            filter_on: false,
            ..Default::default()
        };
        let mut f = SynthFilter::default();
        sync_synth_filter(&idx, 1, &mut f, Some(&own));
        assert!(f.on && !f.lp_hp);
        // The program's own type leaves its bypass to Follow.
        idx.note_written(
            "syntht_filter_model_1",
            filter_model_index(FilterModel::Lp24) as f32,
        );
        sync_synth_filter(&idx, 1, &mut f, Some(&own));
        assert!(!f.on);
    }
}
