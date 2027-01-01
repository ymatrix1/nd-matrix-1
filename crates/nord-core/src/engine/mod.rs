//! Unified 3-Engine, 7-Layer Multitimbral Nord Stage 4 DSP Coordinator (`Stage4Engine`).
//!
//! Spec: `docs/ARCHITECTURE.md`, `docs/specs/effects-and-routing.md`, `docs/specs/morph-and-zones.md`

use crate::fx::{
    AmpCabinet, DelayFilterMode, DelayUnit, FxMorphSet, LayerFxChain, MasterBus, MasterClock,
    ReverbColor, RvbUnit,
};
use crate::midi::{cc, MidiEvent};
use crate::morph::{
    KeybedSplitRouter, LayerId, LayerSceneState, MorphControllers, MorphParameter, MorphSource,
};
use crate::organ::{OrganLayer, RotarySpeed};
use crate::piano::PianoLayer;
use crate::synth::SynthLayer;

pub use aux_kb::{AuxKb, AuxVelocityCurve, NoteRoute};
pub use control_laws::ControlLaws;
pub use extern_menu::{ExternDevice, ExternDevices, ExternMenu};
pub use extern_out::{ExternLayer, ExternState, MidiOut, MidiOutQueue, MIDI_OUT_CAPACITY};
pub use foot_switch::{foot_switch_b_func, FootSwitchB};
pub use host_requests::HostRequests;
pub use midi_menu::{MidiMenuSettings, MidiMode, ProgramRequest, TransposeAt};
pub use organ_trigger::{OrganTrigger, TriggerPoint, LOW_TRIGGER_DELAY_SEC};
pub use output_routing::{
    OutChoice, OutputRouting, RoutingMode, OUTPUT_SOURCES, OUTPUT_TRIM_DB_RANGE, SRC_ORGAN,
    SRC_ROTARY,
};
pub use pedal_assign::{
    PanelFunc, SustainPedalType, TripleFunc, TriplePedal, TripleState, TripleUnit,
};
pub use pedal_jack::ControlPedalType;
pub use pedals::{
    ControlFunc, FootSwitchFunc, PedalSource, PedalState, RightPedal, RotorFunc, SwellFunc,
    B3_SWELL_FLOOR, HALF_PEDAL_MIN,
};
pub use pstick::{
    synth_bend_semitones, PSTICK_DEFAULT_RANGE, PSTICK_MAX_RANGE, PSTICK_MIN_RANGE,
    PSTICK_RANGE_LIST,
};

mod appendix_cc;
mod aux_kb;
mod block;
mod channel_mode;
mod clipboard;
mod clock_sync;
pub mod control_laws;
mod extern_arp;
mod extern_menu;
mod extern_out;
mod firmware_cc;
mod foot_switch;
mod fw_touch_positions;
pub mod fw_velocity_curves;
mod fx_params;
mod generate;
mod handoff;
mod host_requests;
mod layer_init;
mod layer_monitor;
mod live_slots;
mod midi_dispatch;
mod midi_menu;
mod midi_nrpn;
mod midi_out;
pub use block::{FxJob, BLOCK_MAX};
mod knob_edit;
mod mix;
mod morph_clip;
mod organ_modes;
mod organ_morph;
mod organ_sustain;
mod organ_trigger;
mod output_routing;
mod panel_store;
mod pedal_assign;
mod pedal_jack;
mod pedal_panel;
mod pedals;
mod preset_capture;
mod preset_load;
mod program;
mod program_export;
mod program_export_panel;
mod program_extern;
mod program_fx;
mod program_fx_export;
mod program_globals;
mod program_ops;
mod program_perf;
mod pstick;
mod rotary_program;
mod routing;
mod section_edit;
mod settings;
mod sharing;
mod snapshot;
mod sound_init;
mod split_edit;
mod sustain_hold;
pub mod tap_tempo;
mod telemetry;
mod telemetry_cell;
#[cfg(test)]
mod tests_arp_scene;
#[cfg(test)]
mod tests_cc_map;
#[cfg(test)]
mod tests_extern;
#[cfg(test)]
mod tests_firmware_morph;
#[cfg(test)]
mod tests_firmware_routing;
#[cfg(test)]
mod tests_manual_intro;
#[cfg(test)]
mod tests_midix;
#[cfg(test)]
mod tests_mod2_default;
#[cfg(test)]
mod tests_overview;
#[cfg(test)]
mod tests_pedal_mono;
#[cfg(test)]
mod tests_pedals;
#[cfg(test)]
mod tests_program;
#[cfg(test)]
mod tests_program_transpose;
#[cfg(test)]
mod tests_pump_load;
#[cfg(test)]
mod tests_repeated_note_on;
#[cfg(test)]
mod tests_ring_mod_rate;
#[cfg(test)]
mod tests_routing;
#[cfg(test)]
mod tests_run_switches_survive;
#[cfg(test)]
mod tests_sample_layers;
#[cfg(test)]
mod tests_triple_pedal;
#[cfg(test)]
mod tests_wah_pedal;
mod undo;
mod undo_ops;
mod vibrato_ctrl;
mod voice_channels;
mod voice_pool;
mod volume_smooth;
mod vox_vibrato;
mod zone_assign;
pub mod zone_octave;
pub mod zone_table;

pub use clipboard::{Clip, ClipboardError, LayerClip};
pub use fx_params::FxParams;
pub use handoff::{StateMask, UndoHint};
pub use layer_init::LayerInitTarget;
pub use live_slots::{LiveSlots, LIVE_SLOT_COUNT};
pub use morph_clip::MorphClip;
pub use program_fx_export::{invert_fx_chain, LOSSY_FX_FIELDS};
pub use program_ops::{PROGRAM_LEVEL_DB_RANGE, TRANSPOSE_RANGE};
pub use routing::{default_layer_a, zone_leds, zone_leds_for, FirmwareRouting, ProgramRouting};
pub use section_edit::Section;
pub use settings::{
    GlobalSettings, Level3, TonewheelMode, FINE_TUNE_RANGE_CENTS, GLOBAL_TRANSPOSE_RANGE,
    PIANO_LEVEL_DB_RANGE,
};
pub use snapshot::ProgramState;
pub use telemetry::{Telemetry, TelemetrySink, WORDS as TELEMETRY_WORDS};
pub use telemetry_cell::TelemetryCell;
pub use undo::UndoOp;
pub use zone_assign::zone_code;
#[cfg(test)]
mod tests_footprint;
#[cfg(test)]
mod tests_fx_bus;
#[cfg(test)]
mod tests_global_reverb_bypass;
#[cfg(test)]
mod tests_layer_init_keeps;
#[cfg(test)]
mod tests_leslie_bus;
#[cfg(test)]
mod tests_level_chain;
#[cfg(test)]
mod tests_sharing;
#[cfg(test)]
mod tests_telemetry;

pub use organ_modes::model_shares_vibrato;
pub use sharing::FxSharing;

/// Complete 7-layer Nord Stage 4 real-time DSP engine.
#[derive(Debug, Clone)]
pub struct Stage4Engine {
    pub sample_rate: f32,
    pub organ_a: Box<OrganLayer>,
    pub organ_b: Box<OrganLayer>,
    /// Vox / Farf vibrato shared by both organ layers (manual p.20-21); default off, see
    /// [`Self::apply_organ_sharing`].
    pub organ_shared_vibrato: bool,
    vox_vibrato: vox_vibrato::VoxVibrato,
    rotary_program: rotary_program::RotaryProgram,
    pub piano_a: Box<PianoLayer>,
    pub piano_b: Box<PianoLayer>,
    pub synth_a: Box<SynthLayer>,
    pub synth_b: Box<SynthLayer>,
    pub synth_c: Box<SynthLayer>,
    pub fx_chains: Box<[LayerFxChain]>,
    /// Workers for the FX stage of the block render; `None` (the default) is one core.
    fx_pool: Option<std::sync::Arc<crate::fx_pool::FxPool>>,
    /// Columns of the block render ([`block`]).
    block: Box<block::BlockScratch>,
    /// GLOBAL / GROUP effect modes (all off by default); applied by [`Self::apply_fx_sharing`].
    pub fx_sharing: FxSharing,
    /// Shared Reverb of GLOBAL mode (after the rotary and the level faders, manual p.52).
    global_reverb: Box<LayerFxChain>,
    /// Rotary Speaker instance for layers routed `TO ROTARY` (settings mirror `organ_a`).
    rotary_bus: Box<OrganLayer>,
    pub layer_levels: [MorphParameter; 7],
    pub synth_cutoff_morph: [MorphParameter; 3],
    /// Osc Ctrl / resonance / LFO / filter-env morph slots of the three Synth layers; they act only
    /// while `firmware_morph` is on (`synth_morph.rs`, D159).
    pub synth_morph: [crate::synth_morph::SynthMorphSet; 3],
    /// Controller weights follow the ARM law `v / 128` (full at 127) and the five extra synth
    /// morph targets play (D159). Default on since D166; `--legacy-morph` restores `v / 127`.
    pub firmware_morph: bool,
    /// Default on since D322 (owner approval 2026-12-17, oracle evidence only; `--synth-osc-env-morph`
    /// D206, `--legacy-synth-osc-env-morph` and `--legacy-all` turn it off): play the Osc Env Amount
    /// morph slot of the synth layers (`synth_morph.rs`) and the firmware Env To Pitch law
    /// (`48 word level` semitones; VERIFIED against the ORG core 2 oracle, D217 / D222 / D311, ablation 2026-12-17: no hardware clip). Needs `firmware_morph`.
    /// Checked by `tests::pitch_law_matches_every_oracle_row`.
    pub synth_osc_env_morph: bool,
    pub morph_controllers: MorphControllers,
    /// Opt-in (`--organ-drawbar-morph`, D1919): play the program's Morph depths on the organ
    /// drawbars (`engine/organ_morph.rs`).
    pub organ_drawbar_morph: bool,
    pub scene: LayerSceneState,
    pub split_router: KeybedSplitRouter,
    /// Opt-in firmware layer routing mode (default `Off`) and the routing facts of the applied program.
    firmware_routing: FirmwareRouting,
    routing: ProgramRouting,
    pub master_bus: MasterBus,
    pub master_clock: MasterClock,
    /// MIDI channel (0..15) used for global keybed, controller, and program input.
    pub global_midi_channel: Option<u8>,
    /// CC64 follows the firmware: only the exact values 0, 64 (half) and 127 act (D279, default).
    /// `false` (`--legacy-pedal-cc64`) takes CC64 as a continuous depth, `>= 64` down.
    pub firmware_cc64: bool,
    /// Opt-in (`--firmware-sustain-hold`): organ and synth layers hold released keys as the ARM
    /// does, on the half pedal and on sostenuto too (`engine/sustain_hold.rs`).
    pub firmware_sustain_hold: bool,
    /// `--fx-defaults-firmware` (run option): Layer Init moves the FX chain to these defaults too.
    pub(crate) fx_defaults_firmware: bool,
    /// Firmware pedal and pitch stick laws (D495). Volume is on by default.
    pub control_laws: ControlLaws,
    /// Optional direct MIDI channel for each layer; these notes bypass keybed splits.
    pub layer_midi_channels: [Option<u8>; 7],
    /// Aux KB (auxiliary keyboard) configuration.
    pub aux_kb: AuxKb,
    /// Aux KB and Extern velocity curves as the ARM applies them (`fw_velocity_curves.rs`,
    /// default `false`, D22, D1307).
    pub firmware_velocity_curves: bool,
    /// The curves read from the user's OS update file, once preloaded.
    velocity_curves: Option<std::sync::Arc<fw_velocity_curves::VelocityCurves>>,
    velocity_curves_tried: bool,
    /// Pedals, pitch stick and per-layer SUSTPED / PSTICK routing.
    pub pedals: PedalState,
    /// Global System/Sound/Output menu settings (apply with [`Self::set_global_settings`]).
    settings: GlobalSettings,
    /// Extern layer settings and the outgoing MIDI queue.
    pub extern_out: ExternState,
    /// Global MIDI menu settings (Local Control, Sect On, Ctrl / Dev, PC, Transpose MIDI At).
    pub midi_menu: MidiMenuSettings,
    midi_rt: midi_menu::MidiRuntime,
    /// Extern menu: Echo Global, Keyboard Velocity and Device MIDI filters of the Extern layers.
    pub extern_menu: ExternMenu,
    /// Output menu: routing of sections and layers to the four outputs, and output trims.
    pub output_routing: OutputRouting,
    /// Sound menu Organ Keyboard Trigger Point.
    pub organ_trigger: OrganTrigger,
    keys_held: Box<[[[bool; 7]; 128]; 16]>,
    /// Per held `(channel, note)`, one bit for each MIDI channel that pressed it and has not
    /// released it: a host can merge several onto one (`handle_merged_midi`). Read only while
    /// `keys_held` is set; the next fresh strike overwrites it.
    key_sources: Box<[[u16; 128]; 16]>,
    /// Per-program transpose in semitones (`-6..=6`, manual p.40).
    transpose: i8,
    /// Transpose stored in the loaded program (0 when its enable is off); applied only when
    /// `firmware_program_transpose` is on.
    stored_transpose: i8,
    /// Add the loaded program's Transpose (OQ64). Default `true`; `--legacy-program-transpose`.
    pub firmware_program_transpose: bool,
    /// Opt-in (`--zone-transposed-key`): the split and KB zone test sees the transposed key, as
    /// the firmware's does (`docs/research/keydown-zones.md` s2.4). A run option.
    pub zone_transposed_key: bool,
    /// Transpose each held `(channel, note)` key started with, so note-off matches note-on.
    held_transpose: Box<[[i8; 128]; 16]>,
    /// Program Levels offset in dB (manual p.46) and its linear gain (`1.0` when `0 dB`).
    program_level_db: f32,
    /// The program's `MasterClockKbdSync` (`clock_sync`).
    clock_kbd_sync: u8,
    /// Released keys the pedals hold, for the Master Clock restart (`clock_sync`).
    clock_hold: clock_sync::ClockHold,
    /// Audio frames rendered, the age base of the synth voice pool (`voice_pool.rs`).
    synth_pool_frame: u64,
    /// The last note of each firmware voice channel (`voice_channels.rs`).
    synth_channels: voice_channels::Channels,
    program_gain: f32,
    /// Master volume gain as applied, smoothed toward the pedal / MIDI Volume value.
    volume_smoother: volume_smooth::VolumeSmoother,
    /// Layer SOLO ([`Self::set_layer_monitor`]).
    layer_monitor: layer_monitor::LayerMonitor,
    /// CC10 stereo balance, `64` = centre (`firmware_cc.rs`).
    midi_pan: u8,
    pan_smoother: [volume_smooth::VolumeSmoother; 2],
    /// Default on (D1836): the controllers of `firmware_cc.rs`; `--legacy-midi-cc` ignores them.
    pub firmware_midi_cc: bool,
    /// Synth layer faders follow `(v / 127)^2` like the piano and organ layers. VERIFIED: the synth
    /// layer level handler `0xC011BB48` (ids `0xA4..0xA6`) run in the ARM harness stores
    /// `(v / 127)^2` (`-0.05` at 0) for v = 0..127, checked by `tools/arm_layer_level.py`
    /// (D87, `docs/research/synth-layer-level-law.md`).
    pub synth_layer_law: bool,
    /// Default since D1486 (`--legacy-piano-fx1`): a piano layer on the receiver chain also takes the FX core
    /// 1 bus words of its SMP pair (`level_chain::piano_fx1_bus_gain`).
    pub firmware_piano_fx1: bool,
    /// `--piano-fx1-front` (D1621, default off): the FX1 bus word on the input of a piano layer's
    /// rack instead of behind it.
    pub piano_fx1_front: bool,
    /// The firmware Leslie of Organ A, Organ B and the `TO ROTARY` bus while it is switched off,
    /// or built ahead of time, so
    /// switching it on in the audio thread allocates nothing (D483). Engine owned, so program
    /// state, clipboards and layer swaps never copy or drop it.
    pub(crate) leslie_parked: [Option<Box<crate::fx::FwLeslie>>; 3],
    /// On by default since D1314b: the organ Octave Shift is limited by the layer's key zone
    /// as the firmware does it ([`zone_octave`]). A run option, so Layer Init keeps it.
    pub organ_octave_limit: bool,
    /// On by default since D1314b: the same limit on the Piano Octave Shift. A run option.
    pub piano_octave_limit: bool,
    /// The Synth layers follow the SUSTPED bit of the loaded program (`cbin::synth_sustain`), and
    /// the firmware default (on) when no program is loaded. On by default since D1314;
    /// `--legacy-synth-sustain-pedal` keeps them released.
    pub synth_sustain_program: bool,
    /// The organ layers follow the SUSTPED bits of the loaded program (`organ_sustain.rs`);
    /// `--legacy-organ-sustain-pedal` keeps them released.
    pub organ_sustain_program: bool,
    /// Opt-in (`--firmware-appendix-cc`, D1877): the Appendix II controllers of
    /// [`appendix_cc`].
    pub appendix_midi_cc: bool,
    /// Coarse and fine tune as the controllers set them (`appendix_cc/tune.rs`).
    appendix_tune: appendix_cc::TuneParts,
    /// Opt-in (`--program-fx-global`): a loaded program sets [`Stage4Engine::fx_sharing`] from its
    /// GLOBAL effect flags (`cbin::program_flags`). Set with `set_program_fx_global`.
    pub program_fx_global: bool,
    /// The loaded program's panel settings, for STORE (`panel_store.rs`).
    panel_baseline: panel_store::PanelBaseline,
    /// A loaded program sets the pitch stick routing and Synth ranges and the Synth KB Hold
    /// (`cbin::program_perf`). On by default, `--legacy-program-performance` turns it off. Set
    /// with `set_program_performance`.
    pub program_performance: bool,
    /// The Synth layers bend by the firmware law (`pstick::synth_bend_semitones`). On by default,
    /// `--legacy-synth-pstick-law` turns it off. Set with `set_synth_pstick_law`.
    pub synth_pstick_law: bool,
    /// A loaded program applies its KB Hold (on by default, D1678). Set with
    /// `set_program_kb_hold`.
    pub program_kb_hold: bool,
    /// A loaded program sets Extern and Aux KB. Set with `set_program_extern`.
    pub program_extern: bool,
    /// The Extern layers and Aux KB the loaded program switched on.
    program_switched_on: ([bool; 3], bool),
    /// Copy/Paste buffer; survives program changes. Control thread only.
    pub clipboard: Option<Clip>,
    /// Single-level Undo snapshot. Control thread only.
    pub undo: undo::UndoSlot,
    /// Undo / Redo availability told by a control thread that owns the snapshots (see `handoff.rs`).
    undo_hint: UndoHint,
    /// Boxes leaked because the control thread's return queue was full (see `handoff.rs`).
    retire_overflow: u32,
    /// MIDI events handled since start (wraps); published as telemetry.
    midi_in_count: u32,
    /// Where [`Self::publish_telemetry`] stores the snapshot (see `telemetry.rs`).
    telemetry_out: TelemetrySink,
}

/// Builds `make()` and moves it to the heap from a frame of its own. In a debug build the
/// temporaries of a constructor stay allocated until the caller returns, so boxing every layer
/// inside `Stage4Engine::new` would stack all of them at once (TD-05).
#[inline(never)]
fn heap<T>(make: impl FnOnce() -> T) -> Box<T> {
    Box::new(make())
}

/// An organ layer as the engine builds it: the chain level law and its two operands. A bare
/// [`OrganLayer`] keeps the model default.
#[inline(never)]
fn engine_organ(fs: f32) -> OrganLayer {
    let mut organ = OrganLayer::new(fs);
    organ.output_level = crate::organ::OutputLevel::Chain;
    organ.firmware_pipe_velocity = true;
    organ.firmware_b3_chain_swell = true;
    organ.set_percussion_soft_dry(true);
    organ
}

/// A piano layer as the engine builds it: behind the receiver chain the FX1 bus word belongs to.
#[inline(never)]
fn engine_piano(fs: f32) -> PianoLayer {
    let mut piano = PianoLayer::new(fs);
    piano.receiver_chain_scale = true;
    piano
}

/// Seven layer FX chains on the heap, one slice element at a time (a slice clones element by
/// element, where a `Box<[LayerFxChain; 7]>` would copy 40 KB through the stack, TD-05).
fn boxed_fx_chains(fs: f32) -> Box<[LayerFxChain]> {
    (0..7)
        .map(|i| {
            let mut chain = LayerFxChain::new(fs);
            // Chains 4..7 are the synth units: the ARM gives their Mod 1 routines two blocks per
            // call (4 frames), the organ and piano units one block (2 frames), D186.
            chain.mod1_unit_frames = if i >= 4 { 4 } else { 2 };
            // Chains 0 and 1 are the organ layers.
            chain.organ_unit = i < 2;
            // chains follow `LayerId`: two organ, two piano, three synth
            chain.delay_unit = match i {
                0 | 1 => DelayUnit::Organ,
                2 | 3 => DelayUnit::Piano,
                _ => DelayUnit::Synth,
            };
            chain.rvb_unit = match i {
                0 | 1 => RvbUnit::Unmeasured,
                2 | 3 => RvbUnit::Piano,
                _ => RvbUnit::Synth,
            };
            chain
        })
        .collect()
}

impl Stage4Engine {
    /// Creates a pre-allocated 7-layer Stage 4 DSP engine at `sample_rate`.
    pub fn new(sample_rate: f32) -> Self {
        // `apply_decoded_layer` builds a layer-constant `FmProgram` for every `Fm`-mode synth
        // layer regardless of `fw_fm_voice` (D305: the program is kept ready for a flag flip
        // mid-note), so `FmProgram::select`'s CSV-backed caches (the FM band tables, the P-word
        // and type-map tables shared with the opt-in ANALOG path) must already be warm before the
        // first `apply_program` of this engine, not lazily parsed on first use inside `process()`
        // (CodeRabbit, PR #866; this constructor is the one place every caller already treats as
        // not real-time safe, allocating the boxed layers below).
        crate::synth::prepare_fm();
        let fs = sample_rate.max(8000.0);
        let mut engine = Self {
            sample_rate: fs,
            organ_a: heap(|| engine_organ(fs)),
            organ_b: heap(|| engine_organ(fs)),
            organ_shared_vibrato: false,
            vox_vibrato: Default::default(),
            rotary_program: Default::default(),
            piano_a: heap(|| engine_piano(fs)),
            piano_b: heap(|| {
                let mut piano = engine_piano(fs);
                piano.set_pedal_noise_seed(crate::piano::pedal_noise::SECOND_LAYER_SEED);
                piano
            }),
            synth_a: heap(|| SynthLayer::new(fs)),
            synth_b: heap(|| SynthLayer::new(fs).with_fw_lfo_seed(1)),
            synth_c: heap(|| SynthLayer::new(fs).with_fw_lfo_seed(2)),
            fx_chains: boxed_fx_chains(fs),
            fx_pool: None,
            block: heap(block::BlockScratch::default),
            fx_sharing: FxSharing::default(),
            global_reverb: heap(|| LayerFxChain::new(fs)),
            rotary_bus: heap(|| OrganLayer::new(fs)),
            layer_levels: [MorphParameter::new(0.8); 7],
            synth_cutoff_morph: [MorphParameter::new(0.5); 3],
            synth_morph: [crate::synth_morph::SynthMorphSet::default(); 3],
            firmware_morph: true,
            synth_osc_env_morph: true,
            morph_controllers: MorphControllers::default(),
            organ_drawbar_morph: false,
            scene: LayerSceneState::default(),
            split_router: KeybedSplitRouter::default(),
            firmware_routing: FirmwareRouting::default(),
            routing: ProgramRouting::default(),
            master_bus: MasterBus::new(fs),
            master_clock: MasterClock::default(),
            global_midi_channel: Some(0),
            firmware_cc64: true,
            firmware_sustain_hold: false,
            fx_defaults_firmware: false,
            control_laws: ControlLaws::default(),
            layer_midi_channels: [None; 7],
            aux_kb: AuxKb::default(),
            firmware_velocity_curves: false,
            velocity_curves: None,
            velocity_curves_tried: false,
            pedals: PedalState::default(),
            settings: GlobalSettings::default(),
            extern_out: ExternState::default(),
            midi_menu: MidiMenuSettings::default(),
            midi_rt: midi_menu::MidiRuntime::default(),
            extern_menu: ExternMenu::default(),
            output_routing: OutputRouting::default(),
            organ_trigger: OrganTrigger::default(),
            keys_held: Box::new([[[false; 7]; 128]; 16]),
            key_sources: Box::new([[0; 128]; 16]),
            transpose: 0,
            stored_transpose: 0,
            firmware_program_transpose: true,
            zone_transposed_key: false,
            held_transpose: Box::new([[0; 128]; 16]),
            program_level_db: 0.0,
            clock_kbd_sync: 0,
            clock_hold: Default::default(),
            synth_pool_frame: 0,
            synth_channels: voice_channels::NO_CHANNELS,
            program_gain: 1.0,
            volume_smoother: volume_smooth::VolumeSmoother::new(fs),
            layer_monitor: layer_monitor::LayerMonitor::new(fs),
            midi_pan: firmware_cc::PAN_CENTRE,
            pan_smoother: [volume_smooth::VolumeSmoother::new(fs); 2],
            firmware_midi_cc: true,
            synth_layer_law: true,
            firmware_piano_fx1: true,
            piano_fx1_front: false,
            leslie_parked: [None, None, None],
            organ_octave_limit: true,
            piano_octave_limit: true,
            synth_sustain_program: true,
            organ_sustain_program: true,
            appendix_midi_cc: false,
            appendix_tune: Default::default(),
            program_fx_global: false,
            panel_baseline: Default::default(),
            program_performance: true,
            synth_pstick_law: true,
            program_kb_hold: true,
            program_extern: true,
            program_switched_on: Default::default(),
            clipboard: None,
            undo: undo::UndoSlot::default(),
            undo_hint: UndoHint::default(),
            retire_overflow: 0,
            midi_in_count: 0,
            telemetry_out: TelemetrySink::default(),
        };
        // A STORE before any load compares the panel with how it started.
        engine.panel_baseline.shown = engine.panel_values();
        engine
    }

    /// The organ layers and the `TO ROTARY` bus (in that order), each with the slot that parks its
    /// firmware Leslie. None of the three boxes is replaced by Layer Init, Undo or a program load
    /// without [`OrganLayer::swap_engine_owned`].
    pub(crate) fn leslie_units(
        &mut self,
    ) -> [(&mut OrganLayer, &mut Option<Box<crate::fx::FwLeslie>>); 3] {
        let [a, b, bus] = &mut self.leslie_parked;
        [
            (&mut self.organ_a, a),
            (&mut self.organ_b, b),
            (&mut self.rotary_bus, bus),
        ]
    }

    /// The firmware Leslie processor of the `TO ROTARY` bus (`--leslie-bus firmware`), if on.
    pub fn rotary_bus_leslie(&self) -> Option<&crate::fx::FwLeslie> {
        self.rotary_bus.leslie_fw.as_deref()
    }

    /// Renders a single stereo frame `[left, right]` across all 7 layers + 7 FX racks + Master Bus.
    /// This is the Main pair (outputs 1-2); see [`Self::render_frame_multi`] for all four outputs.
    pub fn render_frame(&mut self) -> [f32; 2] {
        let out = self.render_frame_multi();
        [out[0], out[1]]
    }

    /// Per-block control work shared by `process_block` and `process_block_multi`.
    pub(super) fn begin_block(&mut self) {
        self.apply_fx_sharing();
        self.apply_organ_sharing();
    }

    /// Processes an interleaved or dual-channel block in place with zero heap allocations.
    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len());
        self.begin_block();
        let mut out = [[0.0; 4]; BLOCK_MAX];
        for (l, r) in left[..frames]
            .chunks_mut(BLOCK_MAX)
            .zip(right[..frames].chunks_mut(BLOCK_MAX))
        {
            let n = l.len();
            self.render_chunk(&mut out[..n]);
            for ((l, r), f) in l.iter_mut().zip(r).zip(&out) {
                (*l, *r) = (f[0], f[1]);
            }
        }
        self.publish_telemetry();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_engine_is_silent_and_finite() {
        let mut e = Stage4Engine::new(48_000.0);
        for _ in 0..32 {
            assert_eq!(e.render_frame(), [0.0, 0.0]);
        }
    }
}

#[cfg(test)]
mod tests_organ_unit {
    #[test]
    fn only_the_two_organ_chains_are_organ_units() {
        let e = super::Stage4Engine::new(48_000.0);
        let organ: Vec<bool> = e.fx_chains.iter().map(|c| c.organ_unit).collect();
        assert_eq!(organ, [true, true, false, false, false, false, false]);
    }
}
