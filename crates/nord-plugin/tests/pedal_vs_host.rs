//! Pedals and performance CCs versus the block sync: what a player moves stays until the host
//! parameter moves (or a sound is loaded).
//!
//! Own test binary: drives `process()` the way the wrappers do.

use nih_plug::prelude::*;
use nord_core::cbin::ProgramDecoded;
use nord_core::organ::RotarySpeed;
use nord_plugin::NdMatrix1Plugin;
use std::collections::VecDeque;
use std::mem::MaybeUninit;
use std::sync::Arc;

struct Init;
impl InitContext<NdMatrix1Plugin> for Init {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn execute(&self, _task: ()) {}
    fn set_latency_samples(&self, _samples: u32) {}
    fn set_current_voice_capacity(&self, _capacity: u32) {}
}

struct Ctx {
    transport: Transport,
    events: VecDeque<NoteEvent<()>>,
}

impl ProcessContext<NdMatrix1Plugin> for Ctx {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn execute_background(&self, _task: ()) {}
    fn execute_gui(&self, _task: ()) {}
    fn transport(&self) -> &Transport {
        &self.transport
    }
    fn next_event(&mut self) -> Option<NoteEvent<()>> {
        self.events.pop_front()
    }
    fn send_event(&mut self, _event: NoteEvent<()>) {}
    fn set_latency_samples(&self, _samples: u32) {}
    fn set_current_voice_capacity(&self, _capacity: u32) {}
}

fn new_ctx() -> Ctx {
    // SAFETY: `Transport` is plain data; all-zero is a valid value.
    let mut transport: Transport = unsafe { MaybeUninit::zeroed().assume_init() };
    transport.sample_rate = 48_000.0;
    transport.tempo = Some(120.0);
    Ctx {
        transport,
        events: VecDeque::new(),
    }
}

fn config() -> BufferConfig {
    BufferConfig {
        sample_rate: 48_000.0,
        min_buffer_size: None,
        max_buffer_size: 256,
        process_mode: ProcessMode::Realtime,
    }
}

fn activate() -> NdMatrix1Plugin {
    let mut plugin = NdMatrix1Plugin::default();
    let layout = &NdMatrix1Plugin::AUDIO_IO_LAYOUTS[0];
    plugin.library_source = nord_plugin::auto_library::LibrarySource::None;
    assert!(plugin.initialize(layout, &config(), &mut Init));
    plugin
}

/// One 256-frame `process()` block; returns the summed absolute output.
fn process(plugin: &mut NdMatrix1Plugin, ctx: &mut Ctx) -> f32 {
    let (mut l, mut r) = (vec![0.0f32; 256], vec![0.0f32; 256]);
    let mut buffer = Buffer::default();
    // SAFETY: the slices outlive `buffer` and are exactly 256 frames long.
    unsafe {
        buffer.set_slices(256, |o| *o = vec![&mut l[..], &mut r[..]]);
    }
    let mut aux = AuxiliaryBuffers {
        inputs: &mut [],
        outputs: &mut [],
    };
    plugin.process(&mut buffer, &mut aux, ctx);
    l.iter().chain(r.iter()).map(|s| s.abs()).sum()
}

fn cc(ctx: &mut Ctx, cc: u8, value: u8) {
    ctx.events.push_back(NoteEvent::MidiCC {
        timing: 0,
        channel: 0,
        cc,
        value: f32::from(value) / 127.0,
    });
}

/// The block that receives the events, then two more.
fn run(plugin: &mut NdMatrix1Plugin, ctx: &mut Ctx) {
    for _ in 0..3 {
        process(plugin, ctx);
    }
}

fn speeds(plugin: &NdMatrix1Plugin) -> [RotarySpeed; 2] {
    let e = &plugin.engine;
    [e.organ_a.rotary_speed, e.organ_b.rotary_speed]
}

fn with_rotor_toggle_on_the_sustain_pedal() -> NdMatrix1Plugin {
    let mut plugin = activate();
    let p = Arc::get_mut(&mut plugin.params).expect("no editor holds the params");
    p.pedals.right = IntParam::new("Right", 2, IntRange::Linear { min: 0, max: 2 });
    plugin
}

#[test]
fn a_pedal_rotor_toggle_stays_after_the_block() {
    let mut plugin = with_rotor_toggle_on_the_sustain_pedal();
    let mut ctx = new_ctx();
    run(&mut plugin, &mut ctx);
    cc(&mut ctx, 64, 127);
    run(&mut plugin, &mut ctx);
    assert_eq!(speeds(&plugin), [RotarySpeed::Fast; 2]);
    // The next press toggles back.
    cc(&mut ctx, 64, 0);
    cc(&mut ctx, 64, 127);
    run(&mut plugin, &mut ctx);
    assert_eq!(speeds(&plugin), [RotarySpeed::Slow; 2]);
}

#[test]
fn performance_ccs_stay_after_the_block() {
    let mut plugin = activate();
    let mut ctx = new_ctx();
    run(&mut plugin, &mut ctx);
    cc(&mut ctx, 8, 127); // Layer Scene II
    cc(&mut ctx, 108, 127); // Rotary Fast
    cc(&mut ctx, 1, 127); // mod wheel
    cc(&mut ctx, 11, 127); // control pedal
    run(&mut plugin, &mut ctx);
    assert!(plugin.engine.scene.scene_2_active);
    assert_eq!(speeds(&plugin), [RotarySpeed::Fast; 2]);
    let morph = &plugin.engine.morph_controllers;
    assert_eq!((morph.mod_wheel, morph.control_pedal), (1.0, 1.0));
}

/// Replaces the bool params the way a host move reads: `value()` is all the plugin looks at.
fn set_scene(plugin: &mut NdMatrix1Plugin, on: bool) {
    let p = Arc::get_mut(&mut plugin.params).expect("no editor holds the params");
    p.layer_scene_ii = BoolParam::new("Layer Scene II", on);
}

#[test]
fn a_moved_parameter_wins_over_the_pedal() {
    let mut plugin = activate();
    let mut ctx = new_ctx();
    run(&mut plugin, &mut ctx);
    cc(&mut ctx, 8, 127);
    run(&mut plugin, &mut ctx);
    set_scene(&mut plugin, true);
    run(&mut plugin, &mut ctx);
    assert!(plugin.engine.scene.scene_2_active);
    set_scene(&mut plugin, false);
    run(&mut plugin, &mut ctx);
    assert!(!plugin.engine.scene.scene_2_active);
}

#[test]
fn a_program_load_hands_the_morph_sources_back_to_the_host() {
    let mut plugin = activate();
    let mut ctx = new_ctx();
    run(&mut plugin, &mut ctx);
    cc(&mut ctx, 1, 127);
    run(&mut plugin, &mut ctx);
    plugin.load_program(ProgramDecoded::default());
    run(&mut plugin, &mut ctx);
    assert_eq!(plugin.engine.morph_controllers.mod_wheel, 0.0);
}
