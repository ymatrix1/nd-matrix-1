//! Manual p.48-53 behaviours of the Effects bay (`docs/manual-features.tsv`, rows M48 to M53).

use super::Bay;
use crate::modern_ui::bays::{render_effects_bay, render_synth_bay};
use crate::modern_ui::zones::Section;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Vec2};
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
    bay.state
        .fx_ui
        .chains
        .iter_mut()
        .for_each(|c| c.rack_on = false);
    bay.frame(vec![]);
    assert_eq!(leds(&mut bay), off, "the section's effects are off");
}

#[test]
fn a_click_on_a_layer_letter_moves_the_fx_focus() {
    let mut bay = Bay::new();
    let ctx = egui::Context::default();
    let mut time = 0.0;
    // the Synth bay beside the Effects bay; returns where the Synth bay painted `B`
    let mut frame = |bay: &mut Bay, events: Vec<Event>| {
        time += 0.5;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 900.0))),
            events,
            time: Some(time),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::SidePanel::left("synth")
                .exact_width(800.0)
                .show(ctx, |ui| {
                    render_synth_bay(ui, &mut bay.state, &mut bay.modern, &bay.audio);
                });
            egui::CentralPanel::default().show(ctx, |ui| {
                render_effects_bay(ui, &mut bay.state, &mut bay.modern, &bay.audio);
            });
        });
        out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "B" => {
                Some(t.galley.rect.translate(t.pos.to_vec2()).center())
            }
            _ => None,
        })
    };
    let at = frame(&mut bay, vec![]).expect("the layer B letter");
    assert_eq!(bay.state.fx_focus, 0);
    frame(&mut bay, vec![Event::PointerMoved(at)]);
    frame(&mut bay, vec![Bay::button(at, true)]);
    frame(&mut bay, vec![Bay::button(at, false)]);
    frame(&mut bay, vec![]);
    assert_eq!((bay.state.fx_focus, bay.state.fx_ui.synth_layer), (2, 1));
}
