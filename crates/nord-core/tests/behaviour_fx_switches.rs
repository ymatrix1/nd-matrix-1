//! Every effect unit switched on at the panel changes what the player hears
//! (`docs/research/test-coverage-2026-12-29.md`, weak area 4).

#[path = "support/player.rs"]
mod player;

use nord_core::engine::Stage4Engine;
use nord_core::fx::{AmpCabinet, LayerFxChain, Mod1Type, Mod2Type, ReverbModel};
use nord_core::midi::cc;
use nord_core::morph::LayerId;
use player::*;

fn chain(e: &mut Stage4Engine) -> &mut LayerFxChain {
    &mut e.fx_chains[LayerId::PianoA as usize]
}

/// Two short notes and the pause after them, for the effects with a tail.
fn phrase(e: &mut Stage4Engine) -> Audio {
    let mut out = Vec::new();
    for note in [60, 67] {
        press(e, note, 100);
        out.extend(render(e, 0.4));
        release(e, note);
        out.extend(render(e, 0.4));
    }
    out.extend(render(e, 0.5));
    out
}

#[test]
fn the_mod_1_types_differ() {
    assert_all_differ(
        || rig(LayerId::PianoA),
        phrase,
        &[
            ("Tremolo", |e| chain(e).mod1_type = Mod1Type::Tremolo),
            ("Auto Pan", |e| chain(e).mod1_type = Mod1Type::AutoPan),
            ("Ring Mod", |e| chain(e).mod1_type = Mod1Type::RingMod),
            ("Wah", |e| chain(e).mod1_type = Mod1Type::Wah),
            ("Auto Wah", |e| chain(e).mod1_type = Mod1Type::AutoWah),
            ("Pump", |e| chain(e).mod1_type = Mod1Type::Pump),
        ],
    );
}

#[test]
fn the_mod_2_types_differ() {
    assert_all_differ(
        || rig(LayerId::PianoA),
        phrase,
        &[
            ("Chorus", |e| chain(e).mod2_type = Mod2Type::Chorus),
            ("Flanger", |e| chain(e).mod2_type = Mod2Type::Flanger),
            ("Phaser", |e| chain(e).mod2_type = Mod2Type::Phaser),
            ("Vibe", |e| chain(e).mod2_type = Mod2Type::Vibe),
            ("Spin", |e| chain(e).mod2_type = Mod2Type::Spin),
            ("Ensemble", |e| chain(e).mod2_type = Mod2Type::Ensemble),
        ],
    );
}

#[test]
fn every_eq_drive_dynamics_and_delay_control_is_heard() {
    assert_each_is_heard(
        || rig(LayerId::PianoA),
        phrase,
        &[
            ("Drive", |e| chain(e).drive_amount = 0.8),
            ("EQ bass", |e| chain(e).eq_bass_db = 12.0),
            ("EQ mid", |e| chain(e).eq_mid_db = 12.0),
            ("EQ treble", |e| chain(e).eq_treble_db = 12.0),
            ("Compressor", |e| {
                chain(e).comp_enabled = true;
                chain(e).comp_amount = 1.0;
            }),
            ("Delay", |e| chain(e).delay_enabled = true),
            ("Master compressor", |e| {
                control(e, cc::MASTER_COMPRESSOR, 127)
            }),
        ],
    );
}

#[test]
fn the_amp_and_filter_types_differ() {
    assert_all_differ(
        || rig(LayerId::PianoA),
        phrase,
        &[
            ("Amp Small", |e| chain(e).amp_cabinet = AmpCabinet::Small),
            ("Amp JC", |e| chain(e).amp_cabinet = AmpCabinet::Jc),
            ("Amp Twin", |e| chain(e).amp_cabinet = AmpCabinet::Twin),
            ("LP filter", |e| chain(e).amp_cabinet = AmpCabinet::LpFilter),
            ("HP filter", |e| chain(e).amp_cabinet = AmpCabinet::HpFilter),
        ],
    );
}

#[test]
fn the_reverb_types_differ() {
    assert_all_differ(
        || rig(LayerId::PianoA),
        phrase,
        &[
            ("Booth", |e| chain(e).reverb_model = ReverbModel::Booth),
            ("Room", |e| chain(e).reverb_model = ReverbModel::Room),
            ("Stage", |e| chain(e).reverb_model = ReverbModel::Stage),
            ("Spring", |e| chain(e).reverb_model = ReverbModel::Spring),
            ("Hall", |e| chain(e).reverb_model = ReverbModel::Hall),
            ("Cathedral", |e| {
                chain(e).reverb_model = ReverbModel::Cathedral
            }),
        ],
    );
}
