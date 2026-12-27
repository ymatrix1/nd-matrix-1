//! Manual p.48-53 behaviours of the Effects bay (`docs/manual-features.tsv`, rows M48 to M53).

use super::super::effects::render_effects_bay;
use super::super::layer_controls::layer_controls;
use super::Bay;
use crate::audio::AudioHandle;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::zones::Section;
use crate::panel::Stage4PanelState;
use egui::{Event, Modifiers, PointerButton};
use nord_core::fx::{AmpCabinet, Mod1Type, Mod2Type, ReverbModel};

/// Index of the painted text `label` shown.
fn shown(bay: &Bay, label: &str) -> usize {
    bay.texts.iter().filter(|(t, _)| t == label).count()
}

fn shift_click(bay: &mut Bay, label: &str) {
    let pos = bay.at(label);
    bay.frame(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        bay.frame_with(
            Modifiers::SHIFT,
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::SHIFT,
            }],
        );
    }
    bay.frame(vec![]);
}

#[test]
fn a_pressed_layer_button_moves_the_fx_focus() {
    let mut bay = Bay::new();
    bay.modern.kb.press_layer(Section::Piano, 1);
    bay.frame(vec![]);
    bay.click("PP");
    assert!(bay.engine.fx_chains[3].delay_ping_pong, "Piano B");
    bay.modern.kb.press_layer(Section::Synth, 2);
    bay.frame(vec![]);
    bay.click("PP");
    assert!(bay.engine.fx_chains[6].delay_ping_pong, "Synth C");
    bay.modern.kb.press_layer(Section::Organ, 0);
    bay.frame(vec![]);
    assert_eq!(bay.state.fx_focus, 0);
}

#[test]
fn a_program_focus_change_leaves_the_fx_focus() {
    let mut bay = Bay::new();
    bay.modern.kb.select_layer(Section::Piano, 1);
    bay.frame(vec![]);
    assert_eq!(bay.state.fx_focus, 0);
}

#[test]
fn shift_on_the_organ_focus_turns_every_layer_effect_off() {
    let mut bay = Bay::new();
    bay.click("Pno");
    bay.click("DELAY");
    bay.click("COMP");
    bay.click("AMP / EQ");
    bay.click("Glob");
    assert!(bay.engine.fx_chains[2].delay_enabled && bay.engine.fx_chains[2].comp_enabled);
    assert!(bay.engine.fx_sharing.delay_global.is_some());
    shift_click(&mut bay, "Org");
    assert_eq!(bay.engine.fx_sharing, Default::default());
    for (i, c) in bay.engine.fx_chains.iter().enumerate() {
        assert!(!c.delay_enabled && !c.comp_enabled, "chain {i}");
        assert_eq!(c.reverb_model, ReverbModel::Off, "chain {i}");
        assert_eq!(c.mod1_type, Mod1Type::Off, "chain {i}");
        assert_eq!(c.mod2_type, Mod2Type::Off, "chain {i}");
        assert_eq!(c.amp_cabinet, AmpCabinet::Off, "chain {i}");
    }
}

#[test]
fn a_synced_mod1_rate_and_delay_tempo_show_subdivisions() {
    let mut bay = Bay::new();
    bay.click("Off");
    bay.click("Tremolo");
    bay.click("Clk");
    bay.click("1/8");
    assert_eq!(shown(&bay, "1/8"), 2, "the clock box and the Rate knob");
    assert!(bay.engine.fx_chains[0].mod1_sync_beats.is_some());
    bay.click("Clk");
    bay.click("1/4");
    assert_eq!(shown(&bay, "1/4"), 2, "the clock box and the Tempo knob");
    assert!(bay.engine.fx_chains[0].delay_clock_sync);
}

#[test]
fn a_ring_modulator_has_no_clock_and_wah_has_a_pedal_switch() {
    let mut bay = Bay::new();
    bay.click("Off");
    bay.click("RingMod");
    assert_eq!(shown(&bay, "Clk"), 1, "only the Delay");
    bay.click("RingMod");
    bay.click("AutoWah");
    assert_eq!(shown(&bay, "Clk"), 1, "only the Delay");
    bay.click("AutoWah");
    bay.click("Wah");
    assert_eq!(shown(&bay, "Clk"), 2);
    bay.click("Ped");
    assert!(bay.engine.fx_chains[0].mod1_ped);
}

#[test]
fn mod2_has_a_rate_and_an_amount_knob() {
    let mut bay = Bay::new();
    bay.click("Org");
    // painted order of the first `Off`, `Rate` and `Amt`: Mod 1, then Mod 2
    let pos = bay.texts.iter().filter(|(t, _)| t == "Off").nth(1);
    let pos = pos.expect("Mod 2 selector").1.center();
    bay.frame(vec![Event::PointerMoved(pos)]);
    bay.frame(vec![Bay::button(pos, true)]);
    bay.frame(vec![Bay::button(pos, false)]);
    bay.frame(vec![]);
    bay.click("Chorus");
    let rate = bay.engine.fx_chains[0].mod2_rate_hz;
    let amount = bay.engine.fx_chains[0].mod2_amount;
    bay.turn("Rate", 1, 20.0);
    bay.turn("Amt", 1, 20.0);
    let c = &bay.engine.fx_chains[0];
    assert!(c.mod2_rate_hz > rate && c.mod2_amount > amount);
}

#[test]
fn glob_is_set_for_the_compressor_and_the_reverb_on_their_own() {
    let mut bay = Bay::new();
    let nth = |bay: &mut Bay, n: usize| {
        let rect = bay.texts.iter().filter(|(t, _)| t == "Glob").nth(n);
        let pos = rect.expect("Glob chip").1.center();
        bay.frame(vec![Event::PointerMoved(pos)]);
        bay.frame(vec![Bay::button(pos, true)]);
        bay.frame(vec![Bay::button(pos, false)]);
        bay.frame(vec![]);
    };
    // painted order: Delay, Compressor, Reverb
    nth(&mut bay, 1);
    let s = bay.engine.fx_sharing;
    assert_eq!(
        (s.delay_global, s.comp_global, s.reverb_global),
        (None, Some(0), None)
    );
    nth(&mut bay, 2);
    let s = bay.engine.fx_sharing;
    assert_eq!((s.comp_global, s.reverb_global), (Some(0), Some(0)));
}

#[test]
fn comp_amount_and_reverb_mix_knobs_reach_the_engine() {
    let mut bay = Bay::new();
    bay.click("Org");
    bay.click("COMP");
    let comp = bay.engine.fx_chains[0].comp_amount;
    // painted order of `Amt`: Mod 1, Mod 2, Compressor; of `Mix`: Delay, Reverb
    bay.turn("Amt", 2, -20.0);
    assert!(bay.engine.fx_chains[0].comp_amount < comp);
    let mix = bay.engine.fx_chains[0].reverb_mix;
    bay.turn("Mix", 1, 20.0);
    assert!(bay.engine.fx_chains[0].reverb_mix > mix);
}

#[test]
fn one_amp_selector_holds_one_model_filter_or_to_rotary() {
    let mut bay = Bay::new();
    bay.click("Pno");
    let mut now = "EQ only";
    for (label, want) in [
        ("TO ROTARY", AmpCabinet::ToRotary),
        ("HP 24", AmpCabinet::HpFilter),
        ("TWIN", AmpCabinet::Twin),
        ("SMALL", AmpCabinet::Small),
    ] {
        bay.click(now);
        bay.click(label);
        assert_eq!(bay.engine.fx_chains[2].amp_cabinet, want);
        now = label;
    }
}

#[test]
fn the_drive_led_is_painted_only_while_driving() {
    let leds = |bay: &mut Bay| {
        let radius = super::super::effects_units::DRIVE_LED_RADIUS;
        bay.circles
            .iter()
            .filter(|r| (**r - radius).abs() < 1e-3)
            .count()
    };
    let mut bay = Bay::new();
    bay.click("Org");
    let off = leds(&mut bay);
    bay.turn("Drv", 0, 20.0);
    assert!(bay.engine.fx_chains[0].drive_amount > 0.0);
    assert_eq!(leds(&mut bay), off + 1);
}

/// Clicks the letter of `layer` of `section` above the Effects bay, in one window.
fn click_letter(
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    section: Section,
    layer: usize,
) {
    let (audio, _rx) = AudioHandle::new();
    let ctx = egui::Context::default();
    let mut letter = egui::Pos2::ZERO;
    let mut frame = |events: Vec<Event>, letter: &mut egui::Pos2| {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                // the letter button is the first item of the column
                *letter = ui.cursor().min + egui::vec2(8.0, 8.0);
                let mut on = false;
                ui.vertical(|ui| {
                    let kb = &mut modern.kb;
                    layer_controls(ui, "X", &mut on, kb, section, layer, egui::Color32::WHITE);
                });
                render_effects_bay(ui, state, modern, &audio);
            });
        });
    };
    frame(vec![], &mut letter);
    let pos = letter;
    frame(vec![Event::PointerMoved(pos)], &mut letter);
    frame(vec![Bay::button(pos, true)], &mut letter);
    frame(vec![Bay::button(pos, false)], &mut letter);
    frame(vec![], &mut letter);
}

#[test]
fn clicking_a_layer_letter_moves_the_fx_focus() {
    let mut state = Stage4PanelState::default();
    let mut modern = ModernUiState::new(true);
    click_letter(&mut state, &mut modern, Section::Piano, 1);
    assert_eq!((state.fx_focus, state.fx_ui.piano_b), (1, true));
    click_letter(&mut state, &mut modern, Section::Synth, 2);
    assert_eq!((state.fx_focus, state.fx_ui.synth_layer), (2, 2));
    click_letter(&mut state, &mut modern, Section::Organ, 1);
    assert_eq!(state.fx_focus, 0);
}

#[test]
fn every_piano_and_synth_layer_can_be_sent_to_the_rotary() {
    let mut bay = Bay::new();
    let layers = [
        (Section::Piano, 0),
        (Section::Piano, 1),
        (Section::Synth, 0),
        (Section::Synth, 1),
        (Section::Synth, 2),
    ];
    for (i, (section, layer)) in layers.into_iter().enumerate() {
        bay.modern.kb.press_layer(section, layer);
        bay.frame(vec![]);
        bay.click("EQ only");
        bay.click("TO ROTARY");
        assert_eq!(
            bay.engine.fx_chains[2 + i].amp_cabinet,
            AmpCabinet::ToRotary
        );
    }
}

#[test]
fn layer_fx_off_keeps_the_amp_model_for_the_next_switch_on() {
    let mut bay = Bay::new();
    bay.click("EQ only");
    bay.click("JC");
    shift_click(&mut bay, "Org");
    assert_eq!(bay.engine.fx_chains[0].amp_cabinet, AmpCabinet::Off);
    bay.click("AMP / EQ");
    assert_eq!(bay.engine.fx_chains[0].amp_cabinet, AmpCabinet::Jc);
}

#[test]
fn a_synced_knob_picks_the_division_and_keeps_the_free_value() {
    let mut bay = Bay::new();
    bay.click("Off");
    bay.click("Tremolo");
    bay.click("Clk");
    bay.click("1/8");
    let rate = bay.state.fx_ui.chains[0].mod1_rate;
    let beats = bay.engine.fx_chains[0].mod1_sync_beats;
    for _ in 0..3 {
        bay.turn("Rate", 0, 20.0);
    }
    assert_eq!(bay.state.fx_ui.chains[0].mod1_rate, rate);
    assert!(
        bay.engine.fx_chains[0].mod1_sync_beats < beats,
        "a faster division"
    );
    bay.click("Clk");
    bay.click("1/4");
    let ms = bay.state.fx_ui.chains[0].tempo_ms;
    bay.turn("Tempo", 0, -30.0);
    assert_eq!(bay.state.fx_ui.chains[0].tempo_ms, ms);
    assert!(bay.state.fx_ui.chains[0].mst < 5, "a slower division");
}
