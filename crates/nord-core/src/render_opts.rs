//! Opt-in firmware paths shared by `ns4 render-patch` and the GUI (`--tone-source`,
//! `--filter-engine`, `--synth-chain`, `--firmware-fx`, `--measured-laws`, ...). Defaults leave the engine untouched, so default renders stay bit-identical.

use crate::engine::{ControlLaws, FirmwareRouting, Stage4Engine};
use crate::fx::FirmwareFx;
use crate::organ::{OrganLayer, OutputLevel, ToneWheelSource};
use crate::synth::{FilterEngine, PBlock, PSpec, PTableSpec, PWave, SynthChain};

/// EMPIRICAL: the old probe value of the `2 F` stage unit `2 / 1.971` (`synth::fw_filter_law::UNIT_2F`) in thousandths, the value
/// `--synth-fw-filter` gives `--synth-filter-law`.
const SYNTH_FW_FILTER_UNIT_MILLI: u16 = 1015;

/// `--synth-noise-row-oracle`: the white-noise row as `gain/weight2/ratio2/shape/cutoff` in
/// thousandths. EMPIRICAL (oracle, not hardware): the ORG core 2 oscillator output of Boxxx layer
/// A is the noise stage times `P[16] = 0.25` with peak 0.25 (`docs/research/boxxx-ladder-rate-default.md`
/// s8), which the strip chain reproduces at row gain 1.0, not at the D22 fit 0.4.
const NOISE_ROW_ORACLE_MILLI: [i32; 5] = [1000, 0, 1000, 500, 1000];

/// Parses a `--tone-source` value: `default | legacy | firmware | vox | b3wheels`.
pub fn parse_tone_source(v: &str) -> Result<ToneWheelSource, String> {
    match v.to_ascii_lowercase().as_str() {
        "default" | "model" => Ok(ToneWheelSource::ModelDefault),
        "legacy" => Ok(ToneWheelSource::Legacy),
        "firmware" | "pipe" => Ok(ToneWheelSource::Firmware),
        "vox" => Ok(ToneWheelSource::Vox),
        "b3wheels" | "b3" => Ok(ToneWheelSource::B3Wheels),
        "farfisa" | "farfisawheels" => Ok(ToneWheelSource::FarfisaWheels),
        _ => Err(format!(
            "invalid --tone-source '{v}' (expected default|legacy|firmware|vox|b3wheels|farfisa)"
        )),
    }
}

/// Parses an `--organ-level` value: `default | legacy | firmware | chain`.
pub fn parse_organ_level(v: &str) -> Result<OutputLevel, String> {
    match v.to_ascii_lowercase().as_str() {
        "default" | "model" => Ok(OutputLevel::ModelDefault),
        "legacy" => Ok(OutputLevel::Legacy),
        "firmware" => Ok(OutputLevel::Firmware),
        "chain" => Ok(OutputLevel::Chain),
        _ => Err(format!(
            "invalid --organ-level '{v}' (expected default|legacy|firmware|chain)"
        )),
    }
}

/// Parses a `--filter-engine` value: `zdf | firmware`.
pub fn parse_filter_engine(v: &str) -> Result<FilterEngine, String> {
    match v.to_ascii_lowercase().as_str() {
        "zdf" | "default" => Ok(FilterEngine::Zdf),
        "firmware" => Ok(FilterEngine::Firmware),
        _ => Err(format!(
            "invalid --filter-engine '{v}' (expected zdf|firmware)"
        )),
    }
}

/// Parses a `--synth-chain` value: `legacy | strip`.
pub fn parse_synth_chain(v: &str) -> Result<SynthChain, String> {
    match v.to_ascii_lowercase().as_str() {
        "legacy" | "default" => Ok(SynthChain::Legacy),
        "strip" | "firmware" => Ok(SynthChain::FirmwareStrip),
        _ => Err(format!(
            "invalid --synth-chain '{v}' (expected legacy|strip)"
        )),
    }
}

/// Selects the per-voice chain of every synth layer (`None` leaves the engine untouched).
pub fn apply_synth_chain(engine: &mut Stage4Engine, chain: Option<SynthChain>) {
    if let Some(c) = chain {
        engine.synth_a.chain = c;
        engine.synth_b.chain = c;
        engine.synth_c.chain = c;
    }
}

/// Sets the firmware level law of both piano layers (`PianoLayer::firmware_velocity_level`,
/// default on); `ns4 render-patch --legacy-piano-level` turns it off.
pub fn apply_piano_level(engine: &mut Stage4Engine, on: bool) {
    engine.piano_a.firmware_velocity_level = on;
    engine.piano_b.firmware_velocity_level = on;
}

/// Parses an `--b3-tail` value: `on | off`.
pub fn parse_on_off(name: &str, v: &str) -> Result<bool, String> {
    match v.to_ascii_lowercase().as_str() {
        "on" | "true" | "1" => Ok(true),
        "off" | "false" | "0" => Ok(false),
        _ => Err(format!("invalid {name} '{v}' (expected on|off)")),
    }
}

/// The synth layers follow the SUSTPED bits of the loaded program, or the firmware default (on)
/// without a program (the default since D1314); off (`--legacy-synth-sustain-pedal`) keeps them
/// released.
fn apply_synth_sustain(engine: &mut Stage4Engine, on: bool) {
    engine.synth_sustain_program = on;
    let routing = engine.program_routing();
    let flags = match (on, routing.loaded) {
        (false, _) => [false; 3],
        (true, true) => routing.synth_sustain,
        (true, false) => [true; 3],
    };
    engine.pedals.sustped[4..7].copy_from_slice(&flags);
    engine.release_unsustained_synth_notes();
}

/// Selects the B3 processor-tail response of both organ layers' `B3Wheels` source (`None` leaves
/// the engine untouched).
pub fn apply_b3_tail(engine: &mut Stage4Engine, tail: Option<bool>) {
    if let Some(on) = tail {
        engine.organ_a.set_b3_tail(on);
        engine.organ_b.set_b3_tail(on);
    }
}

/// Switches the Farfisa processor stage of both organ layers (`None` leaves the engine untouched).
pub fn apply_farfisa_processor(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_farfisa_processor(on);
        engine.organ_b.set_farfisa_processor(on);
    }
}

/// Switches the firmware percussion dry gain of both organ layers (`None` leaves the engine alone).
pub fn apply_b3_percussion_gain(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_percussion_fw_gain(on);
        engine.organ_b.set_percussion_fw_gain(on);
    }
}

/// Switches the firmware percussion envelope of both organ layers (`None` leaves the engine alone).
pub fn apply_b3_percussion_envelope(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_percussion_fw_env(on);
        engine.organ_b.set_percussion_fw_env(on);
    }
}

/// Switches the B3 Bass processor stage of both organ layers (`None` leaves the engine untouched).
pub fn apply_b3_bass_processor(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_b3_bass_processor(on);
        engine.organ_b.set_b3_bass_processor(on);
    }
}

/// Chooses the exact Bass routines (`Some(true)`) or the fast default (`Some(false)`); `None`
/// leaves the engine untouched.
pub fn apply_b3_bass_exact(engine: &mut Stage4Engine, exact: Option<bool>) {
    if let Some(exact) = exact {
        engine.organ_a.set_b3_bass_exact(exact);
        engine.organ_b.set_b3_bass_exact(exact);
    }
}

/// Switches the tonewheel leakage of the B3 Bass stage on both organ layers (`None` leaves the
/// engine untouched).
pub fn apply_b3_bass_leak(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_b3_bass_leak(on);
        engine.organ_b.set_b3_bass_leak(on);
    }
}

/// `--percussion-b3-only`: both organ layers.
pub fn apply_percussion_b3_only(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_percussion_b3_only(on);
        engine.organ_b.set_percussion_b3_only(on);
    }
}

/// `leslie_rotor_period`: both organ layers and the `TO ROTARY` bus.
fn apply_leslie_rotor_period(engine: &mut Stage4Engine, on: bool) {
    for (organ, _) in engine.leslie_units() {
        organ.legacy_rotor_period = !on;
    }
}

/// `--legacy-b3-top-fold` turns it off: both organ layers.
pub fn apply_b3_top_fold(engine: &mut Stage4Engine, on: bool) {
    engine.organ_a.set_b3_top_fold(on);
    engine.organ_b.set_b3_top_fold(on);
}

/// `--b3-percussion-soft-dry`: both organ layers.
pub fn apply_b3_percussion_soft_dry(engine: &mut Stage4Engine, on: bool) {
    engine.organ_a.set_percussion_soft_dry(on);
    engine.organ_b.set_percussion_soft_dry(on);
}

/// Chooses the fast B3 routines (`Some(true)`) or the exact default (`Some(false)`) on both organ
/// layers; `None` leaves the engine untouched.
pub fn apply_b3_processor_fast(engine: &mut Stage4Engine, fast: Option<bool>) {
    if let Some(fast) = fast {
        engine.organ_a.set_b3_processor_fast(fast);
        engine.organ_b.set_b3_processor_fast(fast);
    }
}

/// Chooses the ARM's key routines in the B3 stage of both organ layers; `None` leaves the engine
/// untouched.
pub fn apply_b3_voice_alloc(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_b3_voice_alloc(on);
        engine.organ_b.set_b3_voice_alloc(on);
    }
}

/// Switches the B3 firmware processor stage of both organ layers (`None` leaves the engine
/// untouched).
pub fn apply_b3_processor(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_b3_processor(on);
        engine.organ_b.set_b3_processor(on);
    }
}

/// Lets the B3 stage of both organ layers run the firmware vibrato / chorus scanner (`None`
/// leaves the engine untouched).
pub fn apply_b3_scanner(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_b3_scanner(on);
        engine.organ_b.set_b3_scanner(on);
    }
}

/// `--b3-scanner-only` on both organ layers.
pub fn apply_b3_scanner_only(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_b3_scanner_only(on);
        engine.organ_b.set_b3_scanner_only(on);
    }
}

/// `--pipe-vibrato` on both organ layers.
pub fn apply_pipe_vibrato(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_pipe_vibrato(on);
        engine.organ_b.set_pipe_vibrato(on);
    }
}

/// `--farfisa-vibrato` on both organ layers.
pub fn apply_farfisa_vibrato(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_farfisa_vibrato(on);
        engine.organ_b.set_farfisa_vibrato(on);
    }
}

/// Selects the amp path of every layer (`Some(true)` firmware drive stage and cabinet, the
/// default; `Some(false)` the engine drive and RBJ cabinet; `None` leaves the engine untouched).
pub fn apply_amp_path(engine: &mut Stage4Engine, firmware: Option<bool>) {
    if let Some(on) = firmware {
        for chain in engine.fx_chains.iter_mut() {
            chain.firmware_fx.amp = on;
        }
    }
}

/// Selects the unity-gain rotary drive law `tanh(g x) / g` of both organ layers (`false` keeps the
/// engine law).
pub fn apply_rotary_unity(engine: &mut Stage4Engine, on: bool) {
    if on {
        engine.organ_a.rotary_drive_unity = true;
        engine.organ_b.rotary_drive_unity = true;
    }
}

/// Opt-in firmware Leslie on both organ layers (`--leslie firmware`): the instruction-level port of
/// the PNO core 1 processor replaces the engine rotary ([`crate::fx::FwLeslie`], `fx-leslie.md`).
/// `gain_db` is applied after it (the booted firmware level is about -50 dB, so the level stage that
/// makes it up in the hardware is open; `0.0` keeps the firmware level).
pub fn apply_leslie_firmware(engine: &mut Stage4Engine, on: bool, gain_db: f32) {
    apply_leslie_firmware_ring(engine, on, gain_db, crate::fx::RingAdvance::ADVANCE);
}

/// [`apply_leslie_firmware`] with an explicit history ring behaviour (`--leslie-ring`).
pub fn apply_leslie_firmware_ring(
    engine: &mut Stage4Engine,
    on: bool,
    gain_db: f32,
    ring: crate::fx::RingAdvance,
) {
    if on {
        for organ in [&mut engine.organ_a, &mut engine.organ_b] {
            organ.leslie_fw = Some(Box::new(new_leslie(ring)));
            organ.leslie_gain = 10f32.powf(gain_db / 20.0);
        }
    }
}

/// The firmware Leslie with the 370 tap FIR0 tail when `NS4_LESLIE_TAIL` names the OS update file
/// or a coefficient file (opt-in; without it the cabinet misses its tail).
fn new_leslie(ring: crate::fx::RingAdvance) -> crate::fx::FwLeslie {
    let mut l = crate::fx::FwLeslie::with_ring(ring);
    l.set_tail(crate::fx::fw_leslie_tail::TailTaps::from_env());
    l
}

/// Builds the parked firmware Leslie of both organ layers and of the `TO ROTARY` bus (about 1.3 MB
/// each), so that switching it on, or restoring the option into a fresh engine at a host reset,
/// allocates nothing on the audio thread (D483).
pub(crate) fn reserve_leslie(engine: &mut Stage4Engine) {
    for (organ, parked) in engine.leslie_units() {
        if organ.leslie_fw.is_none() && parked.is_none() {
            *parked = Some(Box::new(new_leslie(crate::fx::RingAdvance::ADVANCE)));
        }
    }
}

/// Parses a `--leslie-ring` value: `firmware | advance | frozen`.
pub fn parse_leslie_ring(v: &str) -> Result<crate::fx::RingAdvance, String> {
    use crate::fx::RingAdvance;
    match v {
        "firmware" => Ok(RingAdvance::PASS_RESET8),
        "advance" => Ok(RingAdvance::ADVANCE),
        "frozen" => Ok(RingAdvance::FROZEN),
        _ => Err(format!(
            "invalid --leslie-ring '{v}' (expected firmware|advance|frozen)"
        )),
    }
}

/// Name of a ring behaviour as `--leslie-ring` spells it (`custom` for other values).
pub fn leslie_ring_name(r: crate::fx::RingAdvance) -> &'static str {
    use crate::fx::RingAdvance;
    if r == RingAdvance::PASS_RESET8 {
        "firmware"
    } else if r == RingAdvance::ADVANCE {
        "advance"
    } else if r == RingAdvance::FROZEN {
        "frozen"
    } else {
        "custom"
    }
}

/// Rescales the program's rotary drive from the preset unit (0..10, `cbin/organ_preset.rs`) to the
/// engine unit (0..1: `rotary.rs` uses `gain = 1 + 3 drive`). The default program path passes the
/// preset unit through unchanged, so a stored drive of 2.44 reaches the tube law as 2.44 (gain
/// 8.3) instead of 0.244 (gain 1.73): EMPIRICAL, see `docs/research/b3-rotary.md`.
pub fn apply_rotary_scaled(engine: &mut Stage4Engine) {
    for organ in [&mut engine.organ_a, &mut engine.organ_b] {
        organ.rotary_drive = (organ.rotary_drive / 10.0).clamp(0.0, 1.0);
    }
}

/// Rotary drive law (`--rotary-drive engine|unity|scaled`). Both opt-in laws are flags on the organ
/// layer, so they can be switched live and back (EMPIRICAL, `docs/research/b3-rotary.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RotaryDrive {
    /// `tanh(g x)` with the program drive passed through unchanged.
    #[default]
    Engine,
    /// `tanh(g x) / g` (unity small-signal gain).
    Unity,
    /// Program drive rescaled from the preset unit 0..10 to the engine unit 0..1.
    Scaled,
}

/// Parses a `--rotary-drive` value: `engine | unity | scaled`.
pub fn parse_rotary_drive(v: &str) -> Result<RotaryDrive, String> {
    match v.to_ascii_lowercase().as_str() {
        "engine" | "default" => Ok(RotaryDrive::Engine),
        "unity" => Ok(RotaryDrive::Unity),
        "scaled" => Ok(RotaryDrive::Scaled),
        _ => Err(format!(
            "invalid --rotary-drive '{v}' (expected engine|unity|scaled)"
        )),
    }
}

/// Parses an `--amp-path` value: `engine | firmware` (`true` = firmware drive stage).
pub fn parse_amp_path(v: &str) -> Result<bool, String> {
    match v.to_ascii_lowercase().as_str() {
        "firmware" => Ok(true),
        "engine" => Ok(false),
        _ => Err(format!(
            "invalid --amp-path '{v}' (expected engine|firmware)"
        )),
    }
}

/// Parses `--sample-kernel`: `key` (firmware rule, true) or `ratio` (ASSUMED rule, false).
pub fn parse_sample_kernel(v: &str) -> Result<bool, String> {
    match v.to_ascii_lowercase().as_str() {
        "key" => Ok(true),
        "ratio" => Ok(false),
        _ => Err(format!(
            "invalid --sample-kernel '{v}' (expected key|ratio)"
        )),
    }
}

/// Parses `--sample-pitch`: `fw` (firmware exponent tables, true) or `equal` (exact `2^(n/12)`).
pub fn parse_sample_pitch(v: &str) -> Result<bool, String> {
    match v.to_ascii_lowercase().as_str() {
        "fw" | "firmware" => Ok(true),
        "equal" => Ok(false),
        _ => Err(format!("invalid --sample-pitch '{v}' (expected fw|equal)")),
    }
}

/// Applies the opt-in firmware switches to every layer of `engine`.
pub fn apply_firmware_options(
    engine: &mut Stage4Engine,
    tone: Option<ToneWheelSource>,
    filter: Option<FilterEngine>,
    firmware_fx: bool,
) {
    if let Some(t) = tone {
        engine.organ_a.tonewheel_source = t;
        engine.organ_b.tonewheel_source = t;
    }
    if let Some(f) = filter {
        engine.synth_a.filter_engine = f;
        engine.synth_b.filter_engine = f;
        engine.synth_c.filter_engine = f;
    }
    if firmware_fx {
        for chain in engine.fx_chains.iter_mut() {
            chain.firmware_fx = FirmwareFx::ALL;
        }
    }
}

/// Every opt-in firmware switch in one `Copy` value shared by `ns4 render-patch` and the GUI.
///
/// `None` / `false` leave the engine default untouched. [`apply_to`](Self::apply_to) only ever
/// switches paths on (render-patch semantics); [`apply_exact`](Self::apply_exact) also switches
/// them back to the default so a running engine can be A/B toggled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirmwareOptions {
    /// `--tone-source` (`None` = `ModelDefault`).
    pub tone_source: Option<ToneWheelSource>,
    /// `--filter-engine` (`None` = `Zdf`).
    pub filter_engine: Option<FilterEngine>,
    /// `--synth-chain` (`None` = `Legacy`).
    pub synth_chain: Option<SynthChain>,
    /// `--b3-tail on|off` (`None` = the `B3Wheels` default, tail on).
    pub b3_tail: Option<bool>,
    /// `--organ-key-click on|off` (`None` = the engine default, click on): the ASSUMED contact
    /// bounce burst of `organ/keyclick.rs`, see `render_opts_organ_click`.
    pub organ_key_click: Option<bool>,
    /// `--b3-weight-step on|off` (default off): a B3 weight path key event writes its wheel
    /// weights in one sample and plays no noise burst (opt-in, D1979; not part of
    /// `--firmware-all`).
    pub b3_weight_step: bool,
    /// `--pipe-key-click on|off`, default on: off drops the synthetic noise burst of Pipe layers
    /// that play the firmware bank (`organ/keyclick.rs`).
    pub pipe_key_click: Option<bool>,
    /// `--b3-wheel-law on|off` (`None` = off): the firmware tonewheel leakage and Click Level curve
    /// on the `B3Wheels` drawbar weights (`organ/b3_wheel_law.rs`, D500; needs `NS4_WAVE_TABLES`).
    /// [`Self::from_args`] turns it on when that variable names a readable file (D1152).
    pub b3_wheel_law: Option<bool>,
    /// `--b3-key-weights on|off` (`None` = off): the firmware per-key, per-footage taper of the
    /// `B3Wheels` drawbar weights (`organ/b3_key_taper.rs`; needs `NS4_WAVE_TABLES`).
    /// [`Self::from_args`] turns it on when that variable names a readable file (D1158).
    pub b3_key_weights: Option<bool>,
    /// `--b3-percussion-weights on|off` (`None` = off): the firmware per-key weight of the
    /// percussion partial on the `B3Wheels` path (`organ/b3_perc_weights.rs`; needs
    /// `NS4_WAVE_TABLES`).
    pub b3_percussion_weights: Option<bool>,
    /// `--sample-voice-eq on|off` (on by default with a readable OS update file, `None` = leave
    /// the layers alone): the firmware's per-voice sample EQ (`render_opts_sample_eq.rs`).
    pub sample_voice_eq: Option<bool>,
    /// `--sample-vel-filter on|off` (on by default with a readable OS update file, `None` = leave
    /// the layers alone): the firmware's velocity low-pass of samples
    /// (`render_opts_sample_vel.rs`).
    pub sample_vel_filter: Option<bool>,
    /// `--vox-vibrato-program on|off` (`None` leaves the engine; on by default, D1314a): a Vox layer takes its vibrato depth from the
    /// program's Vox vibrato type, not the B3 type (`engine/vox_vibrato.rs`, D1089).
    pub vox_vibrato_program: Option<bool>,
    /// `--leslie-program-fields on|off`, default off: the rotary of a program starts as stored
    /// (speed and stop mode from the bits the firmware reads, mic distance, stop preset;
    /// `engine/rotary_program.rs`).
    pub leslie_program_fields: Option<bool>,
    /// `--vox-key-queue on|off` (`None` = the engine default, on since D1314): the Vox weights of
    /// a key follow the firmware queue order (`organ/vox_queue.rs`, D1104).
    pub vox_key_queue: Option<bool>,
    /// `--farfisa-processor on|off` (`None` = off): the Farfisa key-down weights and measured line
    /// gain of the processor `0x122B85` on `--tone-source farfisa`-style `FarfisaWheels` layers.
    pub farfisa_processor: Option<bool>,
    /// `--b3-bass-processor on|off` (`None` = off): the B3 Bass key stage (generator weights,
    /// window words and measured line gain of the processor `0x122296`); needs `--tone-source
    /// b3wheels` on a B3 Bass layer.
    pub b3_bass_processor: Option<bool>,
    /// `--b3-bass-exact on|off` (`None` = off): the bit identical native Bass routines instead of
    /// the default fast f64 ones (about 1e-5 relative RMS apart, D299); only with the stage on.
    pub b3_bass_exact: Option<bool>,
    /// `--b3-bass-leak on|off` (`None` = off): the ARM's periodic tonewheel leakage in the Bass
    /// stage, after the global Tonewheel Mode (needs `--b3-bass-processor on`).
    pub b3_bass_leak: Option<bool>,
    /// `--percussion-b3-only on|off` (on by default): no percussion partial on a model other than
    /// B3, B3 Bass included (`OrganLayer::set_percussion_b3_only`). `off` and `--legacy-all`
    /// restore the partial on every model.
    pub percussion_b3_only: Option<bool>,
    /// No drawbar dip with Soft percussion, as the ARM sends it
    /// (`OrganLayer::set_percussion_soft_dry`). Default since D1598a;
    /// `--legacy-b3-percussion-soft-dry` and `--legacy-all` keep the 0.7 dip.
    pub b3_percussion_soft_dry: bool,
    /// The top B3 drawbar and percussion partials fold as the ARM folds them
    /// (`OrganLayer::set_b3_top_fold`, D1883). Default; `--legacy-b3-top-fold` and
    /// `--legacy-all` keep the fold at wheel 88 and the silent top percussion keys.
    pub b3_top_fold: bool,
    /// The Leslie rotor updates every 252 ARM ticks (D1616, default on).
    /// `--legacy-leslie-rotor-period` and `--legacy-all` keep 240.
    pub leslie_rotor_period: bool,
    /// `--pipe-steps on|off` (on by default with a readable OS update file, `None` = leave the
    /// layer alone): a Pipe layer steps its bank with the ARM increment words and Fine Tune table
    /// (`organ/pipe_steps.rs`; needs `NS4_WAVE_TABLES`). `--legacy-pipe-steps` and
    /// `--legacy-all` keep the 12-TET ladder.
    pub pipe_steps: Option<bool>,
    /// `--b3-percussion-gain on|off` (on by default, D1314a): the firmware percussion dry gain 0.7 (`DM
    /// 0xB44C0`, D289) instead of the legacy Normal-only 0.708 dip.
    pub b3_percussion_gain: Option<bool>,
    /// `--b3-percussion-envelope on|off` (on by default, D1314a): the firmware percussion envelope and
    /// level ratios (D465) instead of the legacy exponential decay.
    pub b3_percussion_envelope: Option<bool>,
    /// `--b3-processor on|off` (`None` = off): the B3 key stage on the firmware processor
    /// `0x121E2B` (generator `0x121BBE`, key tables per footage); needs `--tone-source b3wheels`
    /// on a B3 layer. It replaces the B3 tail like `--b3-bass-processor` does for Bass.
    pub b3_processor: Option<bool>,
    /// `--b3-processor-fast on|off` (`None` = off): the native f64 routines in the B3 stage
    /// instead of the bit identical ones (not bit identical, about six times less CPU).
    pub b3_processor_fast: Option<bool>,
    /// `--b3-voice-alloc on|off` (`None` = off): the B3 stage takes its voices, contact delays,
    /// percussion trigger and gate from the ARM's key routines instead of captured records (needs
    /// `--b3-processor on`).
    pub b3_voice_alloc: Option<bool>,
    /// `--pipe2-wave on|off` (on by default with a readable OS update file since D1314b, `None` =
    /// leave the layer alone): the `Pipe2` model reads the firmware's y wave of the bank (`organ/pipe2_wave.rs`, needs `NS4_WAVE_TABLES`).
    pub pipe2_wave: Option<bool>,
    /// `--b3-scanner on|off` (`None` = off): the B3 stage runs the firmware vibrato / chorus
    /// scanner for the program's type instead of the native model (needs `--b3-processor on`).
    pub b3_scanner: Option<bool>,
    /// `--b3-scanner-only`: the firmware scanner on the default B3 sum (needs the OS update file).
    pub b3_scanner_only: Option<bool>,
    /// `--farfisa-vibrato on|off` (`None` = off): the Farfisa generator's own LFO, rate and depth
    /// by the program's type, instead of the scanner model (needs `--tone-source farfisawheels`;
    /// `organ/farfisa_lfo.rs`).
    pub farfisa_vibrato: Option<bool>,
    /// `--pipe-vibrato on|off` (`None` = off): a Pipe layer takes vibrato / chorus from the
    /// bank's detuned copies only, without our scanner model (`organ/scanner.rs`).
    pub pipe_vibrato: Option<bool>,
    /// The `FirmwareFx` ports of every FX chain (engine default: only `amp`). `--firmware-fx` sets
    /// every port, `--firmware-reverb` the `reverb` port (Spring and, types 2..11, the multi-tap
    /// routines), `--firmware-fx-ports a,b` the listed ones; `amp` is overridden by `amp_path`.
    pub fx: FirmwareFx,
    /// `--firmware-piano-level`: `PianoLayer::firmware_velocity_level`.
    pub piano_firmware_level: bool,
    /// `--firmware-piano-bus`: `PianoLayer::firmware_bus_scale` (opt-in, ASSUMED receiver scale).
    pub piano_bus_scale: bool,
    /// `--firmware-piano-touch` / `--legacy-piano-touch`: `PianoLayer::firmware_touch` (program
    /// Touch from the firmware velocity curves, VERIFIED against the ARM; the program file bits
    /// VERIFIED by recall of every factory program). On by default since D165;
    /// `--legacy-piano-touch` and `--legacy-all` play the Medium curve for every `.npno` note.
    /// Checked by `tools/arm_touch_curves.py` (`arm-check`),
    /// `test_committed_recall_equals_the_decoder_census_for_every_factory_program`.
    pub piano_touch: bool,
    /// `--piano-slew-fw`: `PianoLayer::firmware_slew` (SMP voice-gain slew, opt-in; D22). The level
    /// follows the unit of the sample scale in use (`piano/smp_unit.rs`).
    pub piano_slew: bool,
    /// `--firmware-piano-dyn-comp`: `PianoLayer::firmware_dyn_comp` (opt-in, D450; not part of
    /// `--firmware-all`). Despite its name this is **not** what the firmware does: it turns Dyn
    /// Comp off, as the LLE did. D450's premise was a harness error
    /// (`docs/research/piano-dyncomp-soft-release.md` section 1); the ARM's law is
    /// `piano_dyn_comp_law`.
    pub piano_dyn_comp: bool,
    /// On by default since D1594 (`--legacy-piano-dyn-comp-law`):
    /// `PianoLayer::firmware_dyn_comp_law`, Dyn Comp as the ARM
    /// computes it (opt-in, D1293; not part of `--firmware-all`).
    pub piano_dyn_comp_law: bool,
    /// `--firmware-piano-extra-mute`: `PianoLayer::firmware_extra_mute` (opt-in, D22; not part of
    /// `--firmware-all`).
    pub piano_extra_mute: bool,
    /// `PianoLayer::firmware_harpsichord_touch` (default, D1757;
    /// `--legacy-piano-harpsichord-touch` turns it off).
    pub piano_harpsichord_touch: bool,
    /// `--firmware-piano-soft-release`: `PianoLayer::firmware_soft_release`, Soft Release from the
    /// sound's own data (opt-in, D1293; not part of `--firmware-all`).
    pub piano_soft_release: bool,
    /// `--firmware-piano-string-res-gate`: `PianoLayer::firmware_string_res_gate`, no String Res
    /// resonance on the sounds the ARM skips (opt-in, D1373; not part of `--firmware-all`).
    pub piano_string_res_gate: bool,
    /// `--firmware-piano-release-time`: `PianoLayer::firmware_release_time`, exponential releases
    /// at the sound's own time (opt-in, D1408; not part of `--firmware-all`).
    pub piano_release_time: bool,
    /// `--firmware-piano-keyup-rate`: `PianoLayer::firmware_key_up_rate`, the key-up voice decays
    /// by its stroke's own rate word (opt-in, D2152; not part of `--firmware-all`).
    pub piano_key_up_rate: bool,
    /// `--firmware-piano-half-pedal`: `PianoLayer::firmware_half_pedal`, the firmware's damping
    /// of a release under a half pedal (opt-in).
    pub piano_half_pedal: bool,
    /// `--firmware-piano-shaped-release`: `PianoLayer::firmware_shaped_release`, the fall of
    /// shaped-release sounds from the OS update file (opt-in).
    pub piano_shaped_release: bool,
    /// `PianoLayer::firmware_clav_release`, the firmware release of Clavinet sounds (default
    /// where `NS4_WAVE_TABLES` names an OS update file, D1862; `--legacy-piano-clav-release`
    /// turns it off).
    pub piano_clav_release: bool,
    /// The firmware's String Res resonance voices (`piano/resonance_voices`), `--firmware-piano-resonance-voices`.
    pub piano_resonance_voices: bool,
    /// `--firmware-piano-deemphasis`: `PianoLayer::firmware_deemphasis`, the sound's own filter on
    /// the sample DSP (opt-in).
    pub piano_deemphasis: bool,
    /// `--firmware-velocity-curves`: `Stage4Engine::firmware_velocity_curves`, the Aux KB and
    /// Extern curves of the OS update file (opt-in, D1307; not part of `--firmware-all`; needs
    /// `NS4_WAVE_TABLES`).
    pub velocity_curves: bool,
    /// `Stage4Engine::firmware_program_transpose` (default on, owner OK 2026-12-22, OQ64;
    /// `--legacy-program-transpose` opts out;
    /// not part of `--firmware-all`).
    pub program_transpose: bool,
    /// Master Clock tap tempo by the firmware's rule (D1617, default on): four taps, the mean of
    /// the last four intervals, at most 240 BPM. `--legacy-tap-tempo` and `--legacy-all` restore
    /// the older rule. Live input only: no render changes.
    pub tap_tempo: bool,
    /// Pedal GAIN as the firmware converts it (`(64 + g) / 64`, `engine/pedal_jack.rs`), on by
    /// default. `--legacy-pedal-gain` and `--legacy-all` restore the 1 to 10 times law.
    pub pedal_gain_law: bool,
    /// `--firmware-master-stage`: `MasterBus::firmware_output` (opt-in, D1081; not part of
    /// `--firmware-all`).
    pub master_stage: bool,
    /// The output safety limiter (`MasterBus::limiter`, on by default, a deliberate deviation from
    /// the hardware; `--legacy-output-limiter` and `--legacy-all` restore the hard clamp). It never
    /// runs under [`Self::master_stage`].
    pub output_limiter: bool,
    /// The master volume moves through the one-pole of the firmware master stage
    /// (`engine/volume_smooth.rs`, default since D1586; `--legacy-master-volume-step` and
    /// `--legacy-all` apply it as a step).
    pub master_volume_smooth: bool,
    /// The MIDI controllers the firmware acts on and the manual does not describe
    /// (`engine/firmware_cc.rs`, default since D1836; `--legacy-midi-cc` and `--legacy-all` ignore
    /// them).
    pub midi_cc: bool,
    /// `--firmware-master-compressor`: `MasterBus::set_firmware_compressor_follow` (opt-in, D1081;
    /// not part of `--firmware-all`, the master-bus position is ASSUMED).
    pub master_compressor: bool,
    /// `--piano-keyup-fw`: `PianoLayer::firmware_key_up` (firmware key-up ratio and decay on the
    /// engine envelope path, D226; on by default, `--legacy-piano-keyup` turns it off).
    pub piano_key_up: bool,
    /// `PianoLayer::firmware_hold_decay`, the SMP's hold decay on a held piano voice (default,
    /// EMPIRICAL SMP law, D1726, see `PianoLayer::firmware_hold_decay`;
    /// `--legacy-piano-hold-decay` turns it off).
    pub piano_hold_decay: bool,
    /// `--piano-stream-edges`: `PianoLayer::firmware_stream_edges`, the hardware's samples at the
    /// start (four positions early) and loop seam of a `.npno` stroke (on by default since D1314b, see
    /// `render_opts_piano_edges`).
    pub piano_stream_edges: bool,
    /// `PianoLayer::firmware_top_undamped`: the keys without a damper ring on after release
    /// (`piano/top_keys.rs`). On by default; `--legacy-piano-top-dampers` and `--legacy-all`
    /// damp them.
    pub piano_top_undamped: bool,
    /// `--firmware-sustain-hold`: `Stage4Engine::firmware_sustain_hold` (opt-in).
    pub sustain_hold: bool,
    /// `--firmware-synth-restrike`: `SynthLayer::firmware_restrike` on the three layers (opt-in).
    pub synth_restrike: bool,
    /// `--pedal-follows-panel`: `TripleState::panel_follows` (ASSUMED, opt-in).
    pub pedal_follows_panel: bool,
    /// `--extern-octave-shift`: `ExternState::panel_octave` (ASSUMED, opt-in, D1929).
    pub extern_octave: bool,
    /// `--piano-unison-fw`: `PianoLayer::firmware_unison` (opt-in, needs the firmware piano
    /// level law; not part of `--firmware-all`).
    pub piano_unison: bool,
    /// `--piano-type-gating`: `PianoLayer::type_gating` (opt-in, manual p.25-26; not part of
    /// `--firmware-all`).
    pub piano_type_gating: bool,
    /// `--firmware-piano-pedal-voices` / `--legacy-piano-pedal-voices`:
    /// `PianoLayer::firmware_pedal_voices` (notes struck with the damper pedal down take the
    /// firmware voice list, EMPIRICAL by the ARM run; on by default since D262, issue #679;
    /// `--legacy-piano-pedal-voices` and `--legacy-all` play the damper-stroke path).
    /// Read from ARM runs that print values; no committed check compares them.
    pub piano_pedal_voices: bool,
    /// `--legacy-pedal-cc64`: `Stage4Engine::firmware_cc64`. On by default since D279 (owner
    /// approved): CC64 acts only on the exact values 0 (up), 64 (half) and 127 (full), EMPIRICAL by
    /// the ARM run; `--legacy-pedal-cc64` and `--legacy-all` take CC64 as a continuous depth.
    /// Read from ARM runs that print values; no committed check compares them.
    pub pedal_cc64: bool,
    /// `--firmware-swell-law`, `--firmware-volume-law`, `--firmware-bend-law`:
    /// `Stage4Engine::control_laws` (D495). Volume is the default (`--legacy-volume-law` opts
    /// out); swell and bend are opt-in and not part of `--firmware-all`.
    pub control_laws: ControlLaws,
    /// `--legacy-piano-soft-pedal`: `PianoLayer::firmware_soft_pedal`. On by default since D279:
    /// the soft pedal strikes the velocity 15 lower with a measured level residual, EMPIRICAL by
    /// the ARM run; `--legacy-piano-soft-pedal` and `--legacy-all` keep the flat 0.76 scale.
    /// Read from ARM runs that print values; no committed check compares them.
    pub piano_soft_pedal: bool,
    /// `--firmware-piano-pedal-restrike` / `--legacy-piano-pedal-restrike`:
    /// `PianoLayer::firmware_pedal_restrike` (a note struck again under the pedal leaves the held
    /// earlier instance ringing and the pedal lift plays one key-up per note; hold word, release
    /// of both pairs at the lift and the single key-up start EMPIRICAL by the ARM run; on by
    /// default since D282, `--legacy-piano-pedal-restrike` and `--legacy-all` damp the old one).
    /// Read from ARM runs that print values; no committed check compares them.
    pub piano_pedal_restrike: bool,
    /// `--legacy-vox`: `OrganLayer::legacy_vox`, the opt-out of the D292 default that renders the
    /// Vox model with the firmware note bank (tone word, `0x12272D` / `0x1229B3`) at the firmware
    /// level law (`K = 1.7`, EMPIRICAL). `--legacy-all` sets it, `--firmware-all` clears it.
    pub legacy_vox: bool,
    /// `--legacy-b3`: `OrganLayer::legacy_b3`, the opt-out of the D225 default that renders the B3
    /// model with the `B3Wheels` generator at the firmware level law (`K = 2.8`, EMPIRICAL).
    /// `--legacy-all` sets it, `--firmware-all` clears it.
    pub legacy_b3: bool,
    /// `--firmware-piano-timbre`: `PianoLayer::firmware_timbre_gain` (the Soft / Mid / Bright timbre as
    /// the per-note gain of the firmware ROM tables, VERIFIED by the ARM run; Soft on a grand or
    /// upright also picks a softer stroke, `piano/soft_stroke.rs`; with `NS4_WAVE_TABLES`
    /// also the timbre filter of the mode, `piano/timbre_filter/`; opt-in, D22).
    /// Checked by `tests::matches_the_arm_oracle_cases`.
    pub piano_timbre_gain: bool,
    /// `--firmware-piano-string-res`: `PianoLayer::firmware_string_res` (String Res picks the
    /// stroke of the extra voice). Opt-in, not part of `--firmware-all`.
    pub piano_string_res: bool,
    /// `--salamander-pedal-noise`: `PianoLayer::set_salamander_pedal_noise`, the pedal noise fitted
    /// to CC BY recordings instead of the default voicing (not firmware). Opt-in, not part of
    /// `--firmware-all`.
    pub salamander_pedal_noise: bool,
    /// `--classic-pedal-noise`: `PianoLayer::set_classic_pedal_noise`, the pedal noise the
    /// default replaced (D1763). Wins over `--salamander-pedal-noise`.
    pub classic_pedal_noise: bool,
    /// `--firmware-piano-chain`: `PianoLayer::receiver_chain_scale` (verified FX path 0.7464 per
    /// `y / 8192` and unit SMP gain, hold gain applied; opt-in, engine unit = DAC fraction
    /// ASSUMED).
    pub piano_chain_scale: bool,
    /// `--firmware-piano-fx1`: the piano layers take the FX core 1 bus words `1.14 x 2.5` behind
    /// the receiver chain, which it turns on (`render_opts_piano_fx1`; default since D1486).
    pub piano_fx1: bool,
    /// `--firmware-appendix-cc`: the Appendix II controllers of `engine/appendix_cc/` are received
    /// (opt-in, D1877; not part of `--firmware-all`, the value law is ASSUMED).
    pub appendix_cc: bool,
    /// `--piano-fx1-front` (D1621, default off): the FX1 bus word in front of the insert effects.
    pub piano_fx1_front: bool,
    /// `--organ-drawbar-morph` (default off): play the program's Morph depths on the organ drawbars.
    pub organ_drawbar_morph: bool,
    /// `--piano-smp-ring`: `PianoLayer::smp_ring_scale`, the SMP ring float scale (OQ20 measurement
    /// mode, see `render_opts_piano_ring`; opt-in).
    pub piano_smp_ring: bool,
    /// `SynthLayer::sample_loop_fw`, see `render_opts_sample_loop` (default since D1769;
    /// `--legacy-sample-loop` and `--legacy-all` turn it off).
    pub sample_loop_fw: bool,
    /// `--sample-string-release`: `SynthLayer::sample_string_release`, see
    /// `render_opts_string_release` (opt-in).
    pub sample_string_release: bool,
    /// `--firmware-piano-layer-law` / `--legacy-piano-layer-law`: the piano layer fader follows
    /// `(v / 127)^2` (VERIFIED end to end on the ARM sender, default since D281; the legacy flag
    /// and `--legacy-all` restore the linear fader).
    /// Checked by `tools/arm_layer_level.py`.
    pub piano_layer_law: bool,
    /// `--fx-defaults firmware`: every FX chain starts from the ARM `Edt_*` default words
    /// (`LayerFxChain::apply_firmware_defaults`, D101; opt-in, no hardware init-patch clip).
    pub fx_defaults: bool,
    /// `--fx-defaults-reset-firmware`: ablation of the audit (bean ns4-3o4j). Writes all eight
    /// table words over the FX settings of a LOADED program (a preset reset, not a default).
    pub fx_defaults_reset: bool,
    /// `--fx-defaults-reset7-firmware`: as above without `reverb_mix` (the seven words that are
    /// already the constructor default since D308), to separate the reset from the reverb word.
    pub fx_defaults_reset7: bool,
    /// The firmware Amp drive and cabinet run at the DSP frame rate 43,402 Hz
    /// (`LayerFxChain::set_fx_rate_match`, D137; default on since D176, `--legacy-fx-rate` turns
    /// it off; `--fx-rate-match` still switches it on).
    pub fx_rate_match: bool,
    /// Skips the FX racks of silent layers (`--fx-idle-skip`, D161; opt-in).
    pub fx_idle_skip: bool,
    /// The synth layer faders follow `(v / 127)^2` (default on, VERIFIED: the handler `0xC011BB48`
    /// run in the ARM harness, D87); `--legacy-synth-layer-law` turns it off.
    /// Checked by `tools/arm_layer_level.py`.
    pub synth_layer_law: bool,
    /// The Vox key timeline and the synth gain de-zipper run on the measured 24 kHz ARM timer tick
    /// (default on, VERIFIED: `docs/research/arm-tick-timers.md`, D131);
    /// `--legacy-1khz-tick` restores the 1 ms tick. The arp gate (`--no-arp-gate`, D168) and PUMP
    /// (OQ36) are not part of this switch.
    /// Checked by `tests::measured_delays_match_the_keydelay_table` (Vox) and
    /// `tests::the_control_tick_is_the_rate_the_arm_gives_the_timer_set_up` (de-zipper).
    pub measured_tick: bool,
    /// The sustain pedal (CC 64) also holds the three synth layers (`PedalState::sustped`), on by
    /// default since D1314: the firmware default of the SUSTPED bit is on and each program carries
    /// its own (EMPIRICAL, `docs/research/synth-sustped.md`, D97); `--legacy-synth-sustain-pedal`
    /// keeps them released.
    /// No committed check reads the firmware default or the stored bits.
    pub synth_sustain_pedal: bool,
    /// `--legacy-organ-sustain-pedal`: the organ layers ignore the program's SUSTPED bits
    /// (`engine/organ_sustain.rs`, default on, D2026).
    pub legacy_organ_sustain_pedal: bool,
    /// `--zone-transposed-key`: `Stage4Engine::zone_transposed_key` (opt-in).
    pub zone_transposed_key: bool,
    /// `--program-fx-global`: a loaded program applies its Compressor / Delay / Reverb GLOBAL flags
    /// (`Stage4Engine::set_program_fx_global`, `docs/research/program-globals.md`). Off by default.
    pub program_fx_global: bool,
    /// `--legacy-program-performance` turns it off: a loaded program applies its pitch stick
    /// switches and ranges and its KB Hold (`Stage4Engine::set_program_performance`). On by
    /// default; `--program-performance` is still accepted.
    pub program_performance: bool,
    /// `--legacy-synth-pstick-law` turns it off: the firmware bend law of the Synth layers
    /// (`Stage4Engine::set_synth_pstick_law`). On by default.
    pub synth_pstick_law: bool,
    /// `--legacy-program-kb-hold` turns it off: a loaded program applies its KB Hold
    /// (`Stage4Engine::set_program_kb_hold`). On by default.
    pub program_kb_hold: bool,
    /// `--legacy-program-extern` turns it off: a loaded program sets the Extern layers and the
    /// Aux KB switch and curve (`Stage4Engine::set_program_extern`). On by default.
    pub program_extern: bool,
    /// `--firmware-morph` / `--legacy-morph`: Wheel / A.T. / Ctrl Ped weigh `v / 128` (full at 127)
    /// like the ARM and the Synth Osc Ctrl, resonance, LFO and filter-env morphs play
    /// (`Stage4Engine::firmware_morph`, D159). VERIFIED by ARM run on 245 series; on by default
    /// since D166 (owner approval 2026-11-18); `--legacy-morph` and `--legacy-all` turn it off.
    /// Checked by `tests::firmware_weight_reproduces_the_arm_run` (the `v / 128` weight; the 245
    /// series are not re-run).
    pub firmware_morph: bool,
    /// `--legacy-arp`: the firmware arpeggiator walk (Up / Down / Up-Down over the whole octave
    /// pool, a single held key retriggers; `SynthLayer::arp_firmware_walk`; D162, D166). On by
    /// default since D166 (owner approval 2026-11-18); `--legacy-arp` and `--legacy-all` turn it
    /// off (and the gate with it). `--arp-fw-walk` and `--arp-firmware` stay accepted.
    pub arp_firmware: bool,
    /// Arp / Poly `E` steps and the plain arpeggio last 2/3 of a step
    /// (`SynthLayer::arp_firmware_gate`). On by default since D168: the ARM never writes the
    /// pattern object flag after its constructor (`docs/research/arp-gate-flag-trace.md`), 2/3 in
    /// 53 ARM-played layers of 30 of the 32 arpeggiator programs. `--no-arp-gate` and `--legacy-arp`
    /// turn it off; `--arp-fw-gate` stays accepted. No hardware clip (OQ32).
    pub arp_firmware_gate: bool,
    /// `--measured-laws`: `SynthLayer::measured_laws` (EMPIRICAL, Audible Genius clips).
    pub measured_laws: bool,
    /// `--synth-shape <0..1>`: strip shape word of the SHAPE oscillator (`fw_shape.rs`) in
    /// thousandths (`None` = the ASSUMED saw placeholder).
    pub synth_shape_milli: Option<u16>,
    /// `--synth-p fitted|gain,w2,r2,shape,cutoff`: the EMPIRICAL oscillator P block of the strip
    /// chain (`synth/p_block.rs`); `None` keeps the single idle oscillator.
    pub synth_p: Option<PSpec>,
    /// `--synth-stages`: `SynthLayer::strip_stages` (noise, Shape Square, SUPER, MULTI firmware stages
    /// on the strip chain; opt-in, voice ratios and weights ASSUMED).
    pub synth_stages: bool,
    /// `--synth-filter-law <scale>`: `SynthLayer::fw_filter_law` (derived filter laws, opt-in): one
    /// cutoff factor on the display Hz for every type (`synth::fw_filter_law`; `1.0147` is the `2 F`
    /// reading, `0.5074` the `F` reading). The resonance table position is `synth_fw_resonance`'s.
    pub synth_filter_law_milli: Option<u16>,
    /// `--synth-super-lp24 <factor>`: `SynthLayer::super_lp24_scale` (opt-in grid of the SUPER wave 0
    /// / LP24 type factor, default 4.4, D113). Stored in thousandths.
    pub synth_super_lp24_milli: Option<u16>,
    /// `--synth-fw-filter` sets `synth_filter_law_milli` to [`SYNTH_FW_FILTER_UNIT_MILLI`] and keeps
    /// leaves the strip stages at their default (see `from_args`); it is a shortcut, not a separate field.
    /// `SynthLayer::fw_resonance` (the firmware resonance table position only; VERIFIED, D214). On by
    /// default since D223; `--legacy-synth-resonance` and `--legacy-all` turn it off.
    /// Checked by `tests::a_recalled_resonance_knob_reaches_the_firmware_table_position`.
    pub synth_fw_resonance: bool,
    /// `--synth-res-smooth`: `SynthLayer::fw_res_smooth`, the firmware pass smoother of the resonance
    /// position (VERIFIED against the oracle, D317). Default on since D327 (guard: 17 clip segments identical);
    /// `--legacy-synth-res-smooth` and `--legacy-all` turn it off; needs `synth_fw_resonance`.
    /// Checked by `tests::native_smoother_equals_the_oracle_step_traces`.
    pub synth_res_smooth: bool,
    /// `SynthLayer::fw_stage3` (raw filter type 3 runs the stage `0x1257B2`, with the chip's cutoff
    /// and resonance words mapped to the host rate). On by default since D1595;
    /// `--legacy-synth-stage3` and `--legacy-all` turn it off.
    pub synth_stage3: bool,
    /// `SynthLayer::knob_words` (cutoff through the firmware word, D490), on by default (D1314a;
    /// `--legacy-synth-knob-words`).
    pub synth_knob_words: bool,
    /// `SynthLayer::fw_pure_waves`: PURE sine, triangle, pulses and SYNC pulses play the firmware
    /// stages (VERIFIED, D1304). On by default (D1319); `--legacy-synth-pure-waves` and
    /// `--legacy-all` turn it off.
    /// Checked by `tests::pulse_words_match_the_arm_capture`,
    /// `tests::pulse_matches_the_stage_model_golden_grid`.
    pub synth_pure_waves: bool,
    /// `--synth-fm-unison`: `SynthLayer::fm_unison` (FM sounds play Unison).
    pub synth_fm_unison: bool,
    /// `SynthLayer::osc_ctrl_fixed` (WAVE and PURE pulse ignore Osc Ctrl). On by default since
    /// D1314; `--legacy-fixed-osc-ctrl` opts out.
    pub synth_fixed_osc_ctrl: bool,
    /// `--synth-fw-osc-ctrl`: `SynthLayer::fw_osc_ctrl` (Osc Ctrl from the knob, the LFO and the
    /// oscillator envelope as the DSP builds it; implies the fixed waves above). On by default since
    /// D1314b; `--legacy-synth-fw-osc-ctrl` opts out.
    pub synth_fw_osc_ctrl: bool,
    /// `SynthLayer::osc_ctrl_env_fw_velocity` (`G / 128`). On by default since D1314b.
    pub synth_osc_ctrl_env_velocity: bool,
    /// `--synth-octave-limit`: `SynthLayer::octave_fw_limit` (Octave Shift stops at +/-2).
    pub synth_octave_limit: bool,
    /// `--organ-octave-limit`: the organ Octave Shift limited by the layer's key zone
    /// (`Stage4Engine::organ_octave_limit`, VERIFIED `0xC01B0F6C`). On by default since D1314b.
    /// Checked by `tools/arm_octave_limit.py` (`--check`).
    pub organ_octave_limit: bool,
    /// `--firmware-pipe-velocity`: `OrganLayer::firmware_pipe_velocity` (Pipe weights carry the
    /// posted velocity term, +6.09 dB; meant with `--organ-level chain`). Default since D1486 (`--legacy-pipe-velocity`).
    pub pipe_velocity: bool,
    /// `--firmware-b3-chain-swell`: `OrganLayer::firmware_b3_chain_swell` (B3 under
    /// `--organ-level chain` without the boot Swell word, +3.92 dB). Default since D1486
    /// (`--legacy-b3-chain-swell`).
    pub b3_chain_swell: bool,
    /// `--piano-octave-limit`: the same firmware limit on the Piano Octave Shift
    /// (`Stage4Engine::piano_octave_limit`). On by default since D1314b.
    pub piano_octave_limit: bool,
    /// `SynthLayer::arp_range_law` (the ARM's arpeggiator RANGE pool), on by default (D1314a;
    /// `--legacy-synth-arp-range-law`).
    pub synth_arp_range_law: bool,
    /// `SynthLayer::arp_step_law` (the ARM's Arp / Poly step selector). On by default since
    /// D1668; `--legacy-synth-arp-step-law`, `--legacy-arp` and `--legacy-all` turn it off.
    pub synth_arp_step_law: bool,
    /// `SynthLayer::arp_late_key` (a first key up to 10 ms after an arpeggio step plays it; needs
    /// the step law). On by default since D1799; `--legacy-synth-arp-late-key` and `--legacy-all`
    /// turn it off.
    pub synth_arp_late_key: bool,
    /// `SynthLayer::arp_accent_law` (the ARM's accent on the key byte). On by default since D1314;
    /// `--legacy-arp-accent-law` opts out.
    pub synth_arp_accent_law: bool,
    /// `SynthLayer::gate_pattern_start`: a Gate pattern takes position 0 at time 0. On by default
    /// since D1655; `--legacy-gate-pattern-start` opts out.
    pub synth_gate_pattern_start: bool,
    /// `SynthLayer::glide_law` (the DSP's glide speed). On by default since D1314;
    /// `--legacy-glide-law` opts out.
    pub synth_glide_law: bool,
    /// `SynthLayer::set_fw_voice_pool`: the ARM's shared 48 voice pool and steal order. On by
    /// default since D1599; `--legacy-synth-voice-pool` opts out.
    pub synth_fw_voice_pool: bool,
    /// `SynthLayer::sample_silence`: a `SAMPLES` layer without its sample is silent. On by
    /// default since D1759; `--legacy-synth-sample-silence` opts out.
    pub synth_sample_silence: bool,
    /// `--synth-vibrato-law`: `SynthLayer::fw_vibrato_law` (the firmware's depth, delay and rate).
    pub synth_vibrato_law: bool,
    /// `SynthLayer::mono_return_law` (Mono returns to the last key). On by default since D1314b.
    pub synth_mono_return_law: bool,
    /// `SynthLayer::mono_hold_window` (Mono Low / High return only within 80 ms). On by default
    /// since D1706; `--legacy-synth-mono-hold-window` opts out.
    pub synth_mono_hold_window: bool,
    /// `SynthLayer::mono_restart` (Mono / Legato retriggers keep the envelope level; plain Mono
    /// restarts on an overlapping key). On by default; `--legacy-synth-mono-restart` opts out.
    pub synth_mono_restart: bool,
    /// `SynthLayer::sample_zone_fw` (sample zones ignore velocity; the later of two wins). On by
    /// default since D1706a; `--legacy-sample-zone-select` opts out.
    pub sample_zone_fw: bool,
    /// Sounding piano and sample voices keep their bank through a sound change (D1826). On by
    /// default; `--legacy-sound-change-cut` stops them as before.
    pub seamless_sound_change: bool,
    /// `SynthLayer::stage_unison`. On by default since D1666 with a readable OS update file (the
    /// voices' start phases); `--synth-stage-unison` turns it on without one.
    pub synth_stage_unison: bool,
    /// `--legacy-synth-stage-unison` / `--legacy-all`: the file does not switch
    /// `synth_stage_unison` on.
    pub legacy_synth_stage_unison: bool,
    /// `--synth-unison-sync`: `SynthLayer::unison_sync` (analog unison voices start in phase).
    /// Opt-in (D1595): the chip starts in phase only on the first note after a load.
    pub synth_unison_sync: bool,
    /// Opt-in `--synth-drive-filter-off` (D1595): `SynthLayer::fw_drive_filter_off`, the Filter
    /// Drive stage on a layer whose filter is off (ASSUMED).
    pub synth_drive_filter_off: bool,
    /// Opt-in `--synth-filter-2f`: `SynthLayer::fw_filter_2f` (low, high and band pass stages at
    /// the chip's synth rate, `docs/research/synth-filter-2f.md`).
    pub synth_filter_2f: bool,
    /// `--synth-osc-stage-rate`: `SynthLayer::fw_osc_stage_rate` (the saw and PURE stages take
    /// the increment per stage sample, `docs/research/synth-osc-stage-rate.md`).
    pub synth_osc_stage_rate: bool,
    /// `--legacy-synth-layer-pan` turns it off: `SynthLayer::layer_pan_law` (the program's synth
    /// layer pan is heard). On by default; `--synth-layer-pan` is still accepted.
    pub synth_layer_pan: bool,
    /// `--synth-voice-channels`: `SynthLayer::voice_channels` (poly Analog layers start on the
    /// firmware's shared voice channels).
    pub synth_voice_channels: bool,
    /// `--synth-fw-shape`: `SynthLayer::fw_shape_waves` (Shape saw stage; Shape triangle does not
    /// depend on it).
    pub synth_fw_shape: bool,
    /// `--synth-osc-env-linear-attack`: `SynthLayer::osc_env_linear_attack` (the osc envelope
    /// attack of the firmware, `docs/research/synth-osc-env-attack.md`). Off by default.
    pub synth_osc_env_linear_attack: bool,
    /// `--synth-fw-rare-waves`: `SynthLayer::fw_rare_waves` (SUB OSC 1 and 2, SYNC 0, SHAPE
    /// SINE 6 on their firmware stages).
    pub synth_fw_rare_waves: bool,
    /// `--synth-unison-gain <factor>`: `SynthLayer::unison_gain` (opt-in, default 1.0).
    pub synth_unison_gain_milli: Option<u16>,
    /// `--synth-unison-weights`: `SynthLayer::unison_fw_weights` (unison as loud as one voice,
    /// per-voice gain `sqrt(2 / N)`; analog and wavetable). On by default (D1314a;
    /// `--legacy-synth-unison-weights`).
    pub synth_unison_weights: bool,
    /// `--synth-filter-gain`: `SynthLayer::filter_type_gain` (oracle filter gain by type, D195);
    /// also selects `--synth-p oracle-rows` unless a later `--synth-p` says otherwise.
    pub synth_filter_gain: bool,
    /// `SynthLayer::fw_cutoff` (the firmware cutoff path). On by default since D2160;
    /// `--legacy-synth-fw-cutoff` and `--legacy-all` turn it off.
    pub synth_fw_cutoff: bool,
    /// `--synth-fw-env-law`: `SynthLayer::fw_env_law` (filter envelope and cutoff LFO in semitones
    /// of the stage coefficient, `127 / 12` octaves at full amount; oracle composition, D200 / D207).
    pub synth_fw_env_law: bool,
    /// Default on: `SynthLayer::fw_env_law_ladder` (the 127 semitone filter envelope law on
    /// Ladder24 layers only; the A:18 Shoreline Whl kick). `--legacy-synth-fw-env-law-ladder` and
    /// `--legacy-all` turn it off; `--synth-fw-env-law-ladder` stays accepted.
    pub synth_fw_env_law_ladder: bool,
    /// Default on since D326: `SynthLayer::fw_lfo_law` (cutoff LFO in semitones, `128 amount lfo`).
    /// `--legacy-synth-lfo-law` and `--legacy-all` turn it off; `--synth-fw-lfo-law` stays accepted.
    pub synth_fw_lfo_law: bool,
    /// `SynthLayer::fw_lfo_unipolar` (the DSP's LFO range). On by default since D1595;
    /// `--legacy-synth-lfo-unipolar` and `--legacy-all` turn it off.
    pub synth_lfo_unipolar: bool,
    /// `SynthLayer::fw_lfo_pitch_unipolar` (the DSP's pitch LFO range). On by default (D2026);
    /// `--legacy-synth-lfo-pitch-unipolar` and `--legacy-all` turn it off.
    pub synth_lfo_pitch_unipolar: bool,
    /// `SynthLayer::fw_lfo_gen` (the firmware's LFO waves, S&H, smoother and clock sync). On by
    /// default since D1678a; `--legacy-synth-fw-lfo-gen` and `--legacy-all` turn it off.
    pub synth_fw_lfo_gen: bool,
    /// `--synth-lfo-clock`: `SynthLayer::lfo_program_clock` (a program's synced LFO runs its Master
    /// Clock division). Default off until the owner decides (D1558, D22).
    pub synth_lfo_clock: bool,
    /// `SynthLayer::fw_filter_drive` (the DSP's Drive stage). On by default since D1595;
    /// `--legacy-synth-filter-drive` and `--legacy-all` turn it off.
    pub synth_filter_drive: bool,
    /// `--synth-ladder-law`: `SynthLayer::fw_ladder_law` (Ladder24 stage at the firmware cutoff
    /// position, type factor 1.0, D276). Strip chain only.
    pub synth_ladder_law: bool,
    /// `SynthLayer::fw_ladder_rate` (the ladder law's pole matched at the host rate, scale 1.0).
    /// Default on since D363 (owner approval 2026-12-21, Boxxx A/B/C listening test; opt-in D336).
    /// `--legacy-synth-ladder-rate` and `--legacy-all` turn it off; `--synth-ladder-rate` stays accepted.
    pub synth_ladder_rate: bool,
    /// `--legacy-synth-ladder-step`: `SynthLayer::fw_ladder_host_rate` off (the pre-D337 path: the
    /// coefficients written for the 86.8 kHz stage rate are stepped once per host sample, so the
    /// cutoff depends on the host rate). Default off (rate independent). The flag also turns
    /// `synth_ladder_rate` off: the exact pole of D363 does not read `fw_ladder_host_rate`.
    pub synth_legacy_ladder_step: bool,
    /// Opt-in `--synth-ladder-oversample` (D1731): `SynthLayer::fw_ladder_oversample`, an open
    /// Ladder24 steps twice per sample on a host below 48 kHz, reached through two unequal
    /// sub-steps over `0.45..0.49 fs` (`fw_ladder_os.rs`). Off is the single step.
    pub synth_ladder_oversample: bool,
    /// `SynthLayer::fw_osc_pre_filter` (the 0.25 oscillator constant at the filter input, as the
    /// firmware chain; opt-in D340). Default on since D363 (owner approval 2026-12-21).
    /// `--legacy-synth-osc-pre-filter` and `--legacy-all` turn it off; `--synth-osc-pre-filter`
    /// stays accepted.
    pub synth_osc_pre_filter: bool,
    /// `--synth-fw-adr-law`: `SynthLayer::fw_adr_law` (amp attack scaled by the key velocity, settled
    /// attack law of the oracle, D210; no 0.5 decay floor, D1153, D1380). Strip chain only.
    pub synth_fw_adr_law: bool,
    /// `--synth-noise-row-oracle`: the PURE white-noise row of the per-wave P table takes gain 1.0
    /// (the oracle oscillator output, `docs/research/boxxx-oracle-corrections.md`) instead of the
    /// EMPIRICAL 0.4 of D22. Opt-in: it fails the 17-clip guard on `synth_leaky`.
    pub synth_noise_row_oracle: bool,
    /// `--synth-settled-rates`: `SynthLayer::settled_rates` (the settled envelope rate tables on the
    /// default strip chain, D212 / D237). Strip chain only. On by default (D1314a;
    /// `--legacy-synth-settled-rates`).
    pub synth_settled_rates: bool,
    /// `--synth-osc-env-morph` / `--legacy-synth-osc-env-morph`: `Stage4Engine::synth_osc_env_morph`
    /// (the Osc Env Amount morph of the synth layers is played and Env To Pitch follows the firmware
    /// law, D206 / D217; needs the firmware morph; on by default since D322, owner approval
    /// 2026-12-17 on oracle evidence only; `--legacy-synth-osc-env-morph` and `--legacy-all` turn it off).
    pub synth_osc_env_morph: bool,
    /// `--synth-knob-laws` / `--no-synth-knob-laws`: `SynthLayer::knob_laws` (the strip chain takes
    /// the envelope rate indices straight from the stored knobs, `index = knob - 64`, EMPIRICAL
    /// run; on by default since D57, off in `--legacy-all`).
    /// No committed check repeats the run.
    pub synth_knob_laws: bool,
    /// `--synth-wave-bank`: `SynthLayer::wave_bank` (WAVE layers play the firmware stage `0x1247B6`
    /// on the strip chain; opt-in: every wave plays the one boot table, OQ22).
    pub synth_wave_bank: bool,
    /// `SynthLayer::fw_fm_voice` (`Fm` layers play `fw_fm::FmVoice`, the firmware stages
    /// `0x124269` / `0x12453F`, instead of the ASSUMED phase-modulation placeholder). On by default
    /// since D1595 (opt-in D305); `--legacy-synth-fw-fm` and `--legacy-all` turn it off. ASSUMED:
    /// level and `x` (`DM(I2-5)`, `X_DEFAULT = 0.2`, see `fw_fm/voice.rs`).
    pub synth_fw_fm: bool,
    /// `--synth-fm-phases`: `SynthLayer::fm_note_phases`, the DSP's note-on operator phases of
    /// the firmware FM voice (opt-in, needs `--synth-fw-fm`).
    pub synth_fm_phases: bool,
    /// `--sample-kernel key|ratio`: the `SAMPLES` oscillator picks its 12-tap kernel with the
    /// firmware key rule (`sinc::key_rule`; VERIFIED run and key field, D40) instead of the
    /// ASSUMED ratio rule. On by default; `ratio` (and `--legacy-all`) selects the old rule.
    /// Checked by `tests::rule_matches_the_firmware_runs_for_every_key`.
    pub sample_kernel_key: bool,
    /// `--sample-pitch fw|equal`: the `SAMPLES` oscillator takes its zone, step, kernel key,
    /// fine tune, Fast Atk start and glide / vibrato / Legato pitch from the firmware (VERIFIED,
    /// `docs/research/sample-pitch-census.md`). Default since D1769; `equal`,
    /// `--legacy-sample-pitch` and `--legacy-all` restore equal temperament.
    /// Checked by `tests::step_join_matches_the_oracle_for_the_nine_notes`.
    pub sample_pitch_fw: bool,
    /// `--sample-unison-fw`: `SynthLayer::sample_unison_fw`, Unison on the sample's neighbouring
    /// zones. Opt-in: the output side and the slot change are ASSUMED. Needs `sample_pitch_fw`.
    pub sample_unison_fw: bool,
    /// `--sample-octave-slots-fw`: `SynthLayer::sample_slots_fw`, Mono / Legato sample voices move
    /// between four octave zones. Opt-in: the crossfade is ASSUMED. Needs `sample_pitch_fw`.
    pub sample_slots_fw: bool,
    /// `--sample-deemphasis`: the `SAMPLES` oscillator plays each stroke through the SY unpacker's
    /// 1-pole tail filter (`cbin::sample_tail`, VERIFIED; D1317). On by default since D1314b.
    /// Checked by `tests::the_pairs_are_the_arm_literal_pool`.
    pub sample_deemphasis: bool,
    /// `--sample-map-gain`: `SynthLayer::sample_map_gain` (a sample note's level is its file's
    /// map gains, not the stroke gain). Opt-in: the sample path's absolute level is not matched
    /// (`docs/research/sample-map-gain.md`).
    pub sample_map_gain: bool,
    /// `--firmware-synth-velocity` / `--legacy-synth-velocity`: `SynthLayer::firmware_velocity` (amp
    /// and filter-envelope velocity laws of the ORG core 2 pass, EMPIRICAL against `sharc-org`; file
    /// bits EMPIRICAL by the program recall, the multiply inside the voice ASSUMED). On by default
    /// since D142 (owner approval 2026-11-17); `--legacy-synth-velocity` and `--legacy-all` turn it off.
    /// No committed check compares the engine with `sharc-org`.
    pub synth_velocity_fw: bool,
    /// `--firmware-routing` / `--legacy-routing`: section / layer enables and per-layer KB zones
    /// as the program stores them ([`FirmwareRouting`]). On by default since D73: the zone key
    /// ranges (D22 criterion 2, `zone-key-ranges.md`) and the loader's layer enable rule
    /// (`engine-routing.md` s7) are VERIFIED. `--legacy-routing` and `--legacy-all` turn it off.
    /// Checked by `tools/arm_zone_map.py`, `tools/arm_program_routing.py`.
    pub firmware_routing: bool,
    /// `--amp-path engine|firmware`: `FirmwareFx::amp` on every chain (`None` = the engine default,
    /// firmware drive stage on; `Some(false)` = engine drive and RBJ cabinet).
    pub amp_path: Option<bool>,
    /// `--legacy-pump`: the engine PUMP model (`fx/mod1_dynamic.rs`) in place of the firmware
    /// routine `0x122D2C`, which is the default since D134 (`FirmwareFx::pump`).
    pub legacy_pump: bool,
    /// `--rotary-drive engine|unity|scaled`.
    pub rotary_drive: RotaryDrive,
    /// `--organ-level firmware|legacy`: the organ output level law ([`OutputLevel`]): the swell
    /// word, the squared layer level and the bus gain `ORGAN_BUS_GAIN` on the firmware organ
    /// paths.
    pub organ_level: OutputLevel,
    /// `--leslie firmware|engine`: the firmware Leslie processor instead of the engine rotary.
    pub leslie_firmware: bool,
    /// `--leslie-gain-db <dB>`: gain after the firmware Leslie in millidecibel (default 0).
    pub leslie_gain_mdb: i32,
    /// `--leslie-ring firmware|advance|frozen`: the history ring pointers of the firmware Leslie
    /// (default `advance`: 4 words per call; `firmware`: re-based every 8 calls like the booted
    /// pass routine; `frozen`: the first oracle state, `fx-leslie.md` s10).
    pub leslie_ring: crate::fx::RingAdvance,
    /// `--leslie-drive boot|program`: `program` writes the program's Leslie drive into the drive
    /// words of the firmware Leslie as the ARM does (VERIFIED words; default `boot` = 0).
    /// Checked by `tests::the_drive_words_match_the_oracle_for_2000_calls`.
    pub leslie_drive: bool,
    /// `--leslie-bus firmware|engine`: the firmware Leslie on the `TO ROTARY` bus of the Piano and
    /// Synth layers, with the ring, gain and drive options above. Independent of `--leslie`
    /// (the organ layers). Default `engine`: the feed is not verified (D22, `leslie-bus.md`).
    pub leslie_bus: bool,
    /// `--rotary-cabinet on|off`: opt-in cabinet colour on the native rotary (default off,
    /// `docs/research/organ-rotary-cabinet.md`).
    pub rotary_cabinet: bool,
}

/// The engine defaults: every opt-in path off, except the firmware piano level, which is the
/// default for `.npno` sounds (D23).
impl Default for FirmwareOptions {
    fn default() -> Self {
        Self {
            tone_source: None,
            filter_engine: None,
            synth_chain: Some(SynthChain::FirmwareStrip),
            b3_tail: None,
            organ_key_click: None,
            b3_weight_step: false,
            pipe_key_click: None,
            b3_wheel_law: None,
            b3_key_weights: None,
            b3_percussion_weights: None,
            sample_voice_eq: None,
            sample_vel_filter: None,
            pipe_steps: None,
            vox_vibrato_program: Some(true),
            leslie_program_fields: None,
            vox_key_queue: None,
            farfisa_processor: None,
            b3_bass_processor: None,
            b3_bass_exact: None,
            b3_bass_leak: None,
            percussion_b3_only: Some(true),
            b3_percussion_soft_dry: true,
            b3_top_fold: true,
            leslie_rotor_period: true,
            b3_percussion_gain: Some(true),
            b3_percussion_envelope: Some(true),
            b3_processor: None,
            b3_processor_fast: None,
            b3_voice_alloc: None,
            pipe2_wave: None,
            b3_scanner: None,
            b3_scanner_only: None,
            farfisa_vibrato: None,
            pipe_vibrato: None,
            fx: FirmwareFx::DEFAULT,
            piano_firmware_level: true,
            piano_bus_scale: false,
            piano_touch: true,
            piano_slew: false,
            piano_dyn_comp: false,
            piano_dyn_comp_law: true,
            piano_extra_mute: false,
            piano_harpsichord_touch: true,
            piano_soft_release: false,
            piano_string_res_gate: false,
            piano_release_time: false,
            piano_key_up_rate: false,
            piano_half_pedal: false,
            piano_shaped_release: false,
            piano_clav_release: true,
            piano_resonance_voices: false,
            piano_deemphasis: false,
            velocity_curves: false,
            program_transpose: true,
            tap_tempo: true,
            pedal_gain_law: true,
            master_stage: false,
            output_limiter: true,
            master_volume_smooth: true,
            midi_cc: true,
            master_compressor: false,
            piano_key_up: true,
            piano_hold_decay: true,
            piano_stream_edges: true,
            piano_top_undamped: true,
            sustain_hold: false,
            synth_restrike: false,
            pedal_follows_panel: false,
            extern_octave: false,
            piano_unison: false,
            piano_type_gating: false,
            piano_pedal_voices: true,
            pedal_cc64: true,
            control_laws: ControlLaws::default(),
            piano_soft_pedal: true,
            piano_pedal_restrike: true,
            legacy_vox: false,
            legacy_b3: false,
            piano_timbre_gain: false,
            piano_string_res: false,
            salamander_pedal_noise: false,
            classic_pedal_noise: false,
            piano_chain_scale: false,
            piano_fx1: true,
            appendix_cc: false,
            piano_fx1_front: false,
            organ_drawbar_morph: false,
            piano_smp_ring: false,
            sample_loop_fw: true,
            sample_string_release: false,
            piano_layer_law: true,
            fx_defaults: false,
            fx_defaults_reset: false,
            fx_defaults_reset7: false,
            fx_rate_match: true,
            fx_idle_skip: false,
            synth_layer_law: true,
            measured_tick: true,
            synth_sustain_pedal: true,
            legacy_organ_sustain_pedal: false,
            zone_transposed_key: false,
            program_fx_global: false,
            program_performance: true,
            synth_pstick_law: true,
            program_kb_hold: true,
            program_extern: true,
            firmware_morph: true,
            arp_firmware: true,
            arp_firmware_gate: true,
            measured_laws: false,
            synth_shape_milli: None,
            synth_p: Some(PSpec::Table(PTableSpec::BUILTIN)),
            synth_stages: true,
            synth_filter_law_milli: None,
            synth_super_lp24_milli: None,
            synth_fw_resonance: true,
            synth_res_smooth: true,
            synth_pure_waves: true,
            synth_stage3: true,
            synth_knob_words: true,
            synth_fm_unison: false,
            synth_fixed_osc_ctrl: true,
            synth_fw_osc_ctrl: true,
            synth_osc_ctrl_env_velocity: true,
            synth_octave_limit: false,
            organ_octave_limit: true,
            pipe_velocity: true,
            b3_chain_swell: true,
            piano_octave_limit: true,
            synth_arp_range_law: true,
            synth_arp_step_law: true,
            synth_arp_late_key: true,
            synth_arp_accent_law: true,
            synth_gate_pattern_start: true,
            synth_glide_law: true,
            synth_fw_voice_pool: true,
            synth_sample_silence: true,
            synth_mono_return_law: true,
            synth_mono_hold_window: true,
            synth_mono_restart: true,
            sample_zone_fw: true,
            seamless_sound_change: true,
            synth_vibrato_law: true,
            synth_stage_unison: false,
            legacy_synth_stage_unison: false,
            synth_unison_sync: false,
            synth_drive_filter_off: false,
            synth_filter_2f: false,
            synth_osc_stage_rate: false,
            synth_layer_pan: true,
            synth_voice_channels: false,
            synth_fw_shape: false,
            synth_osc_env_linear_attack: false,
            synth_fw_rare_waves: false,
            synth_unison_gain_milli: None,
            synth_unison_weights: true,
            synth_filter_gain: false,
            synth_fw_cutoff: true,
            synth_fw_env_law: false,
            synth_fw_env_law_ladder: true,
            synth_fw_lfo_law: true,
            synth_lfo_unipolar: true,
            synth_lfo_pitch_unipolar: true,
            synth_fw_lfo_gen: true,
            synth_lfo_clock: false,
            synth_filter_drive: true,
            synth_ladder_law: true,
            synth_ladder_rate: true,
            synth_legacy_ladder_step: false,
            synth_ladder_oversample: false,
            synth_osc_pre_filter: true,
            synth_fw_adr_law: false,
            synth_noise_row_oracle: false,
            synth_settled_rates: true,
            synth_osc_env_morph: true,
            synth_knob_laws: true,
            synth_wave_bank: false,
            synth_fw_fm: true,
            synth_fm_phases: false,
            sample_kernel_key: true,
            sample_pitch_fw: true,
            sample_unison_fw: false,
            sample_slots_fw: false,
            sample_deemphasis: true,
            sample_map_gain: false,
            synth_velocity_fw: true,
            firmware_routing: true,
            amp_path: None,
            legacy_pump: false,
            rotary_drive: RotaryDrive::Engine,
            organ_level: OutputLevel::Chain,
            leslie_firmware: false,
            leslie_gain_mdb: 0,
            leslie_ring: crate::fx::RingAdvance::ADVANCE,
            leslie_drive: false,
            leslie_bus: false,
            rotary_cabinet: false,
        }
    }
}

/// `--pipe-steps` on both organ layers (reads the OS update file at setup time).
pub fn apply_pipe_steps(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        for organ in [&mut engine.organ_a, &mut engine.organ_b] {
            if on != organ.pipe_steps_loaded() {
                organ.set_pipe_steps(on);
            }
        }
    }
}

impl FirmwareOptions {
    /// Every opt-in path off and the legacy piano velocity response (`--legacy-all`).
    pub fn legacy_all() -> Self {
        Self {
            synth_chain: Some(SynthChain::Legacy),
            synth_p: None,
            synth_stages: false,
            synth_filter_law_milli: None,
            synth_super_lp24_milli: None,
            synth_fw_resonance: false,
            synth_res_smooth: false,
            synth_pure_waves: false,
            synth_stage3: false,
            synth_fw_fm: false,
            synth_knob_words: false,
            synth_fm_unison: false,
            synth_fixed_osc_ctrl: false,
            synth_fw_osc_ctrl: false,
            synth_osc_ctrl_env_velocity: false,
            synth_octave_limit: false,
            organ_octave_limit: false,
            pipe_velocity: false,
            piano_fx1: false,
            piano_fx1_front: false,
            organ_drawbar_morph: false,
            organ_level: OutputLevel::ModelDefault,
            b3_chain_swell: false,
            piano_octave_limit: false,
            synth_arp_range_law: false,
            b3_percussion_soft_dry: false,
            b3_top_fold: false,
            leslie_rotor_period: false,
            pipe_key_click: None,
            synth_arp_step_law: false,
            synth_arp_late_key: false,
            synth_arp_accent_law: false,
            synth_gate_pattern_start: false,
            synth_glide_law: false,
            synth_fw_voice_pool: false,
            synth_sample_silence: false,
            synth_mono_return_law: false,
            synth_mono_hold_window: false,
            synth_mono_restart: false,
            sample_zone_fw: false,
            seamless_sound_change: false,
            synth_vibrato_law: false,
            synth_stage_unison: false,
            legacy_synth_stage_unison: true,
            synth_unison_sync: false,
            synth_drive_filter_off: false,
            synth_filter_2f: false,
            synth_osc_stage_rate: false,
            synth_layer_pan: false,
            synth_voice_channels: false,
            synth_fw_shape: false,
            synth_osc_env_linear_attack: false,
            synth_fw_rare_waves: false,
            synth_unison_gain_milli: None,
            synth_unison_weights: false,
            synth_filter_gain: false,
            synth_fw_cutoff: false,
            synth_fw_env_law: false,
            synth_fw_env_law_ladder: false,
            synth_fw_lfo_law: false,
            synth_lfo_unipolar: false,
            synth_lfo_pitch_unipolar: false,
            synth_fw_lfo_gen: false,
            synth_lfo_clock: false,
            synth_filter_drive: false,
            synth_ladder_law: false,
            synth_ladder_rate: false,
            synth_legacy_ladder_step: false,
            synth_ladder_oversample: false,
            synth_osc_pre_filter: false,
            synth_fw_adr_law: false,
            synth_noise_row_oracle: false,
            synth_settled_rates: false,
            synth_osc_env_morph: false,
            synth_knob_laws: false,
            synth_velocity_fw: false,
            piano_firmware_level: false,
            piano_touch: false,
            piano_pedal_voices: false,
            pedal_cc64: false,
            control_laws: ControlLaws::OFF,
            program_transpose: false,
            tap_tempo: false,
            pedal_gain_law: false,
            piano_soft_pedal: false,
            piano_pedal_restrike: false,
            legacy_vox: true,
            legacy_b3: true,
            classic_pedal_noise: true,
            vox_vibrato_program: Some(false),
            leslie_program_fields: None,
            percussion_b3_only: Some(false),
            b3_percussion_gain: Some(false),
            b3_percussion_envelope: Some(false),
            piano_layer_law: false,
            fx_rate_match: false,
            synth_layer_law: false,
            measured_tick: false,
            synth_sustain_pedal: false,
            legacy_organ_sustain_pedal: true,
            zone_transposed_key: false,
            program_fx_global: false,
            program_performance: false,
            synth_pstick_law: false,
            program_kb_hold: false,
            program_extern: false,
            vox_key_queue: Some(false),
            firmware_morph: false,
            arp_firmware: false,
            arp_firmware_gate: false,
            piano_stream_edges: false,
            piano_top_undamped: false,
            piano_dyn_comp_law: false,
            piano_key_up: false,
            piano_clav_release: false,
            piano_hold_decay: false,
            piano_harpsichord_touch: false,
            sample_deemphasis: false,
            sample_map_gain: false,
            sample_pitch_fw: false,
            sample_loop_fw: false,
            pipe2_wave: Some(false),
            pipe_steps: Some(false),
            sample_kernel_key: false,
            firmware_routing: false,
            fx: FirmwareFx::LEGACY,
            output_limiter: false,
            master_volume_smooth: false,
            midi_cc: false,
            ..Self::default()
        }
    }

    /// Every verified firmware path on (`--firmware-all`): firmware tone wheels, firmware filter,
    /// strip chain, firmware FX, firmware piano level. `measured_laws` (EMPIRICAL) stays off.
    pub fn firmware_all() -> Self {
        Self {
            tone_source: Some(ToneWheelSource::Firmware),
            filter_engine: Some(FilterEngine::Firmware),
            synth_chain: Some(SynthChain::FirmwareStrip),
            b3_tail: None,
            organ_key_click: None,
            b3_weight_step: false,
            pipe_key_click: None,
            b3_wheel_law: None,
            b3_key_weights: None,
            b3_percussion_weights: None,
            sample_voice_eq: None,
            sample_vel_filter: None,
            pipe_steps: None,
            vox_vibrato_program: Some(true),
            leslie_program_fields: None,
            vox_key_queue: None,
            farfisa_processor: None,
            b3_bass_processor: None,
            b3_bass_exact: None,
            b3_bass_leak: None,
            percussion_b3_only: Some(true),
            b3_percussion_soft_dry: true,
            b3_top_fold: true,
            leslie_rotor_period: true,
            b3_percussion_gain: Some(true),
            b3_percussion_envelope: Some(true),
            b3_processor: None,
            b3_processor_fast: None,
            b3_voice_alloc: None,
            pipe2_wave: None,
            b3_scanner: None,
            b3_scanner_only: None,
            farfisa_vibrato: None,
            pipe_vibrato: None,
            fx: FirmwareFx::ALL,
            piano_firmware_level: true,
            piano_bus_scale: false,
            piano_touch: true,
            piano_slew: false,
            piano_dyn_comp: false,
            piano_dyn_comp_law: true,
            piano_extra_mute: false,
            piano_harpsichord_touch: true,
            piano_soft_release: false,
            piano_string_res_gate: false,
            piano_release_time: false,
            piano_key_up_rate: false,
            piano_half_pedal: false,
            piano_shaped_release: false,
            piano_clav_release: true,
            piano_resonance_voices: false,
            piano_deemphasis: false,
            velocity_curves: false,
            program_transpose: true,
            tap_tempo: true,
            pedal_gain_law: true,
            master_stage: false,
            // not a firmware behaviour, so --firmware-all keeps it
            output_limiter: true,
            master_volume_smooth: true,
            midi_cc: true,
            master_compressor: false,
            piano_key_up: true,
            piano_hold_decay: true,
            piano_stream_edges: true,
            piano_top_undamped: true,
            sustain_hold: false,
            synth_restrike: false,
            pedal_follows_panel: false,
            extern_octave: false,
            piano_unison: false,
            piano_type_gating: false,
            piano_pedal_voices: true,
            pedal_cc64: true,
            control_laws: ControlLaws::default(),
            piano_soft_pedal: true,
            piano_pedal_restrike: true,
            legacy_vox: false,
            legacy_b3: false,
            piano_timbre_gain: false,
            piano_string_res: false,
            salamander_pedal_noise: false,
            classic_pedal_noise: false,
            piano_chain_scale: false,
            piano_fx1: true,
            appendix_cc: false,
            piano_fx1_front: false,
            organ_drawbar_morph: false,
            piano_smp_ring: false,
            sample_loop_fw: true,
            sample_string_release: false,
            piano_layer_law: true,
            fx_defaults: false,
            fx_defaults_reset: false,
            fx_defaults_reset7: false,
            fx_rate_match: true,
            fx_idle_skip: false,
            synth_layer_law: true,
            measured_tick: true,
            synth_sustain_pedal: true,
            legacy_organ_sustain_pedal: false,
            zone_transposed_key: false,
            program_fx_global: false,
            program_performance: true,
            synth_pstick_law: true,
            program_kb_hold: true,
            program_extern: true,
            firmware_morph: true,
            arp_firmware: true,
            arp_firmware_gate: true,
            measured_laws: false,
            synth_shape_milli: None,
            synth_p: Some(PSpec::Table(PTableSpec::BUILTIN)),
            synth_stages: true,
            synth_filter_law_milli: None,
            synth_super_lp24_milli: None,
            synth_fw_resonance: true,
            synth_res_smooth: true,
            synth_pure_waves: true,
            synth_stage3: true,
            synth_knob_words: true,
            synth_fm_unison: false,
            synth_fixed_osc_ctrl: true,
            synth_fw_osc_ctrl: true,
            synth_osc_ctrl_env_velocity: true,
            synth_octave_limit: false,
            organ_octave_limit: true,
            pipe_velocity: true,
            b3_chain_swell: true,
            piano_octave_limit: true,
            synth_arp_range_law: true,
            synth_arp_step_law: true,
            synth_arp_late_key: true,
            synth_arp_accent_law: true,
            synth_gate_pattern_start: true,
            synth_glide_law: true,
            synth_fw_voice_pool: true,
            synth_sample_silence: true,
            synth_mono_return_law: true,
            synth_mono_hold_window: true,
            synth_mono_restart: true,
            sample_zone_fw: true,
            seamless_sound_change: true,
            synth_vibrato_law: true,
            synth_stage_unison: false,
            legacy_synth_stage_unison: false,
            synth_unison_sync: false,
            synth_drive_filter_off: false,
            synth_filter_2f: false,
            synth_osc_stage_rate: false,
            synth_layer_pan: true,
            synth_voice_channels: false,
            synth_fw_shape: false,
            synth_osc_env_linear_attack: false,
            synth_fw_rare_waves: false,
            synth_unison_gain_milli: None,
            synth_unison_weights: true,
            synth_filter_gain: false,
            synth_fw_cutoff: true,
            synth_fw_env_law: false,
            synth_fw_env_law_ladder: true,
            synth_fw_lfo_law: true,
            synth_lfo_unipolar: true,
            synth_lfo_pitch_unipolar: true,
            synth_fw_lfo_gen: true,
            synth_lfo_clock: false,
            synth_filter_drive: true,
            synth_ladder_law: true,
            synth_ladder_rate: true,
            synth_legacy_ladder_step: false,
            synth_ladder_oversample: false,
            synth_osc_pre_filter: true,
            synth_fw_adr_law: false,
            synth_noise_row_oracle: false,
            synth_settled_rates: true,
            synth_osc_env_morph: true,
            synth_knob_laws: true,
            synth_wave_bank: false,
            synth_fw_fm: true,
            synth_fm_phases: false,
            sample_kernel_key: true,
            sample_pitch_fw: true,
            sample_unison_fw: false,
            sample_slots_fw: false,
            sample_deemphasis: true,
            sample_map_gain: false,
            synth_velocity_fw: true,
            firmware_routing: true,
            amp_path: None,
            legacy_pump: false,
            rotary_drive: RotaryDrive::Engine,
            organ_level: OutputLevel::Chain,
            leslie_firmware: false,
            leslie_gain_mdb: 0,
            leslie_ring: crate::fx::RingAdvance::ADVANCE,
            leslie_drive: false,
            leslie_bus: false,
            rotary_cabinet: false,
        }
    }

    /// Parses the shared flags from a CLI argument list; unknown arguments are ignored so a host
    /// binary can mix in its own flags. Presets (`--firmware-all`, `--legacy-all`) apply first,
    /// then individual flags override them. `NS4_WAVE_TABLES` turns the WAVE bank on by default
    /// (see [`crate::render_opts_wave`]).
    pub fn from_args(args: &[String]) -> Result<Self, String> {
        let env = std::env::var(crate::render_opts_wave::WAVE_TABLES_ENV).ok();
        Self::from_args_with_env(args, env.as_deref())
    }

    /// [`Self::from_args`] with the value of `NS4_WAVE_TABLES` passed in for the WAVE-bank default,
    /// so a test that compares against the defaults does not depend on the caller's environment.
    pub(crate) fn from_args_with_env(
        args: &[String],
        wave_tables_env: Option<&str>,
    ) -> Result<Self, String> {
        let has = |name: &str| args.iter().any(|a| a == name);
        let value = |name: &str| {
            args.iter()
                .position(|a| a == name)
                .and_then(|i| args.get(i + 1))
                .map(String::as_str)
        };
        let mut o = Self::default();
        if has("--firmware-all") {
            o = Self::firmware_all();
        }
        if has("--legacy-all") {
            o = Self::legacy_all();
        }
        if let Some(v) = value("--tone-source") {
            o.tone_source = Some(parse_tone_source(v)?);
        }
        if let Some(v) = value("--filter-engine") {
            o.filter_engine = Some(parse_filter_engine(v)?);
        }
        if let Some(v) = value("--synth-chain") {
            o.synth_chain = Some(parse_synth_chain(v)?);
        }
        if let Some(v) = value("--organ-key-click") {
            o.organ_key_click = Some(parse_on_off("--organ-key-click", v)?);
        }
        if let Some(v) = value("--b3-weight-step") {
            o.b3_weight_step = parse_on_off("--b3-weight-step", v)?;
        }
        if let Some(v) = value("--vox-key-queue") {
            o.vox_key_queue = Some(parse_on_off("--vox-key-queue", v)?);
        }
        if let Some(v) = value("--pipe-key-click") {
            o.pipe_key_click = Some(parse_on_off("--pipe-key-click", v)?);
        }
        if let Some(v) = value("--leslie-program-fields") {
            o.leslie_program_fields = Some(parse_on_off("--leslie-program-fields", v)?);
        }
        if let Some(v) = value("--vox-vibrato-program") {
            o.vox_vibrato_program = Some(parse_on_off("--vox-vibrato-program", v)?);
        }
        if let Some(v) = value("--b3-key-weights") {
            o.b3_key_weights = Some(parse_on_off("--b3-key-weights", v)?);
            if o.b3_key_weights == Some(true) && !crate::organ::b3_key_weights_status()? {
                return Err("--b3-key-weights on needs NS4_WAVE_TABLES (an OS update file)".into());
            }
        }
        // D1158: the key taper is the default wherever `NS4_WAVE_TABLES` names a file it can be
        // read from; `--b3-key-weights off` and `--legacy-all` keep the captured weights.
        if o.b3_key_weights.is_none() {
            o.b3_key_weights = crate::render_opts_organ_click::default_with_image(
                has("--legacy-all"),
                wave_tables_env,
                || {
                    matches!(
                        crate::organ::b3_key_weights_status_of(wave_tables_env),
                        Ok(true)
                    )
                },
            );
        }
        // The Pipe wheel steps follow the same rule; `--legacy-pipe-steps` is applied later.
        if o.pipe_steps.is_none() {
            o.pipe_steps = crate::render_opts_organ_click::default_with_image(
                has("--legacy-all"),
                wave_tables_env,
                || {
                    matches!(
                        crate::organ::pipe_steps_status_of(wave_tables_env),
                        Ok(true)
                    )
                },
            );
        }
        // D1314b: the `Pipe2` wave is the default with a readable file, like the organ tables.
        if o.pipe2_wave.is_none() {
            o.pipe2_wave = crate::render_opts_organ_click::default_with_image(
                has("--legacy-all"),
                wave_tables_env,
                || {
                    matches!(
                        crate::organ::pipe2_wave_status_of(wave_tables_env),
                        Ok(true)
                    )
                },
            );
        }
        if let Some(v) = value("--sample-voice-eq") {
            o.sample_voice_eq = Some(parse_on_off("--sample-voice-eq", v)?);
            if o.sample_voice_eq == Some(true) && !crate::synth::sample_eq_status()? {
                return Err(
                    "--sample-voice-eq on needs NS4_WAVE_TABLES (an OS update file)".into(),
                );
            }
        } else if has("--sample-voice-eq") {
            return Err("--sample-voice-eq needs on or off".into());
        }
        if o.sample_voice_eq.is_none() {
            o.sample_voice_eq = crate::render_opts_sample_eq::default_sample_voice_eq(
                has("--legacy-all"),
                wave_tables_env,
                || matches!(crate::synth::sample_eq_status_of(wave_tables_env), Ok(true)),
            );
        }
        if let Some(v) = value("--sample-vel-filter") {
            o.sample_vel_filter = Some(parse_on_off("--sample-vel-filter", v)?);
            if o.sample_vel_filter == Some(true) && !crate::synth::sample_vel_status()? {
                return Err(
                    "--sample-vel-filter on needs NS4_WAVE_TABLES (an OS update file)".into(),
                );
            }
        } else if has("--sample-vel-filter") {
            return Err("--sample-vel-filter needs on or off".into());
        }
        if o.sample_vel_filter.is_none() {
            o.sample_vel_filter = crate::render_opts_sample_vel::default_sample_vel_filter(
                has("--legacy-all"),
                wave_tables_env,
                || {
                    matches!(
                        crate::synth::sample_vel_status_of(wave_tables_env),
                        Ok(true)
                    )
                },
            );
        }
        if let Some(v) = value("--b3-percussion-weights") {
            o.b3_percussion_weights = Some(parse_on_off("--b3-percussion-weights", v)?);
            if o.b3_percussion_weights == Some(true) && !crate::organ::b3_perc_weights_status()? {
                return Err(
                    "--b3-percussion-weights on needs NS4_WAVE_TABLES (an OS update file)".into(),
                );
            }
        }
        // D1314a: like the key taper, the percussion key weights are the default with a readable
        // file; `--b3-percussion-weights off` and `--legacy-all` keep the 4' column.
        if o.b3_percussion_weights.is_none() {
            o.b3_percussion_weights = crate::render_opts_organ_click::default_with_image(
                has("--legacy-all"),
                wave_tables_env,
                || {
                    matches!(
                        crate::organ::b3_perc_weights_status_of(wave_tables_env),
                        Ok(true)
                    )
                },
            );
        }
        if let Some(v) = value("--pipe-steps") {
            o.pipe_steps = Some(parse_on_off("--pipe-steps", v)?);
            if o.pipe_steps == Some(true) && !crate::organ::pipe_steps_status()? {
                return Err("--pipe-steps on needs NS4_WAVE_TABLES (an OS update file)".into());
            }
        }
        if let Some(v) = value("--b3-wheel-law") {
            o.b3_wheel_law = Some(parse_on_off("--b3-wheel-law", v)?);
            if o.b3_wheel_law == Some(true) && !crate::organ::b3_wheel_law_status()? {
                return Err("--b3-wheel-law on needs NS4_WAVE_TABLES (an OS update file)".into());
            }
        }
        // D1152: the law is the default wherever `NS4_WAVE_TABLES` names a file it can be read
        // from; `--b3-wheel-law off` and `--legacy-all` keep the native weights.
        if o.b3_wheel_law.is_none() {
            o.b3_wheel_law = crate::render_opts_organ_click::default_with_image(
                has("--legacy-all"),
                wave_tables_env,
                || {
                    matches!(
                        crate::organ::b3_wheel_law_status_of(wave_tables_env),
                        Ok(true)
                    )
                },
            );
        }
        if let Some(v) = value("--b3-tail") {
            o.b3_tail = Some(parse_on_off("--b3-tail", v)?);
        }
        if let Some(v) = value("--farfisa-processor") {
            o.farfisa_processor = Some(parse_on_off("--farfisa-processor", v)?);
            if o.farfisa_processor == Some(true) {
                // a named but unusable OS update file is an error, as for the WAVE tables; an unset
                // variable is not (the stage falls back to the non-firmware model, D22)
                crate::organ::farfisa_firmware_status()?;
            }
        }
        if let Some(v) = value("--b3-percussion-gain") {
            o.b3_percussion_gain = Some(parse_on_off("--b3-percussion-gain", v)?);
        }
        if let Some(v) = value("--b3-percussion-envelope") {
            o.b3_percussion_envelope = Some(parse_on_off("--b3-percussion-envelope", v)?);
        }
        if let Some(v) = value("--b3-bass-processor") {
            o.b3_bass_processor = Some(parse_on_off("--b3-bass-processor", v)?);
            if o.b3_bass_processor == Some(true) {
                // a named but unusable OS update file is an error, as for the WAVE tables; an unset
                // variable is not (the stage is not built and the layer plays the stage-off model)
                crate::organ::b3_bass_firmware_status()?;
            }
        }
        if let Some(v) = value("--b3-bass-exact") {
            o.b3_bass_exact = Some(parse_on_off("--b3-bass-exact", v)?);
        }
        if let Some(v) = value("--b3-bass-leak") {
            o.b3_bass_leak = Some(parse_on_off("--b3-bass-leak", v)?);
        }
        // the spelling of D1578a, from before the default: `off` is the legacy opt-out
        if let Some(v) = value("--b3-percussion-soft-dry") {
            o.b3_percussion_soft_dry = parse_on_off("--b3-percussion-soft-dry", v)?;
        }
        if let Some(v) = value("--percussion-b3-only") {
            o.percussion_b3_only = Some(parse_on_off("--percussion-b3-only", v)?);
        }
        if let Some(v) = value("--pipe2-wave") {
            o.pipe2_wave = Some(parse_on_off("--pipe2-wave", v)?);
            if o.pipe2_wave == Some(true) && !crate::organ::pipe2_wave_status()? {
                return Err("--pipe2-wave on needs NS4_WAVE_TABLES (the OS update file)".into());
            }
        }
        if let Some(v) = value("--b3-scanner-only") {
            o.b3_scanner_only = Some(parse_on_off("--b3-scanner-only", v)?);
            if o.b3_scanner_only == Some(true) {
                // a named but unusable OS update file is an error; an unset variable is not
                crate::organ::b3_bass_firmware_status()?;
            }
        }
        // D1827: the scanner sections are the default wherever `NS4_WAVE_TABLES` names a readable
        // file; `--b3-scanner-only off` and `--legacy-all` keep the native scanner.
        if o.b3_scanner_only.is_none() {
            o.b3_scanner_only = crate::render_opts_organ_click::default_with_image(
                has("--legacy-all"),
                wave_tables_env,
                || {
                    matches!(
                        crate::organ::b3_bass_firmware_status_of(wave_tables_env),
                        Ok(true)
                    )
                },
            );
        }
        if let Some(v) = value("--b3-scanner") {
            o.b3_scanner = Some(parse_on_off("--b3-scanner", v)?);
        }
        if let Some(v) = value("--b3-voice-alloc") {
            o.b3_voice_alloc = Some(parse_on_off("--b3-voice-alloc", v)?);
        }
        if let Some(v) = value("--pipe-vibrato") {
            o.pipe_vibrato = Some(parse_on_off("--pipe-vibrato", v)?);
        }
        if let Some(v) = value("--farfisa-vibrato") {
            o.farfisa_vibrato = Some(parse_on_off("--farfisa-vibrato", v)?);
        }
        // the processor path includes the generator's vibrato LFO unless it is switched off
        if o.farfisa_processor == Some(true) && o.farfisa_vibrato.is_none() {
            o.farfisa_vibrato = Some(true);
        }
        if let Some(v) = value("--b3-processor-fast") {
            o.b3_processor_fast = Some(parse_on_off("--b3-processor-fast", v)?);
        }
        if let Some(v) = value("--b3-processor") {
            o.b3_processor = Some(parse_on_off("--b3-processor", v)?);
            if o.b3_processor == Some(true) {
                crate::organ::b3_bass_firmware_status()?;
            }
        }
        if has("--firmware-fx") {
            o.fx = FirmwareFx::ALL;
        }
        if has("--firmware-reverb") {
            o.fx.reverb = true;
        }
        if let Some(v) = value("--firmware-fx-ports") {
            o.fx.enable_ports(v)?;
        }
        if has("--legacy-fx-ports") {
            o.fx = FirmwareFx::PRE_PARITY;
        }
        if has("--legacy-reverb") || has("--engine-reverb") {
            // D410: the engine FDN reverb of D22 and D173; every other port of the default stays
            // on, and it wins over `--firmware-reverb` / `--firmware-fx` given before it.
            o.fx.reverb = false;
            o.fx.reverb_mix = false;
        }
        if has("--legacy-mod2") {
            o.fx.mod2 = false;
        }
        o.piano_firmware_level |= has("--firmware-piano-level");
        if has("--legacy-piano-level") {
            o.piano_firmware_level = false;
        }
        o.piano_bus_scale |= has("--firmware-piano-bus");
        o.piano_touch |= has("--firmware-piano-touch");
        if has("--legacy-piano-touch") {
            o.piano_touch = false;
        }
        o.synth_velocity_fw |= has("--firmware-synth-velocity");
        if has("--legacy-synth-velocity") {
            o.synth_velocity_fw = false;
        }
        o.piano_slew |= has("--piano-slew-fw");
        o.program_transpose |= has("--firmware-program-transpose");
        if has("--legacy-program-transpose") {
            o.program_transpose = false;
        }
        if has("--legacy-tap-tempo") {
            o.tap_tempo = false;
        }
        if has("--legacy-pedal-gain") {
            o.pedal_gain_law = false;
        }
        o.piano_dyn_comp |= has("--firmware-piano-dyn-comp");
        o.piano_dyn_comp_law |= has("--firmware-piano-dyn-comp-law");
        o.piano_extra_mute |= has("--firmware-piano-extra-mute");
        o.piano_harpsichord_touch |= has("--firmware-piano-harpsichord-touch");
        o.piano_soft_release |= has("--firmware-piano-soft-release");
        o.piano_string_res_gate |= has("--firmware-piano-string-res-gate");
        o.piano_release_time |= has("--firmware-piano-release-time");
        o.piano_key_up_rate |= has("--firmware-piano-keyup-rate");
        o.piano_half_pedal |= has("--firmware-piano-half-pedal");
        o.piano_deemphasis |= has("--firmware-piano-deemphasis");
        if has("--firmware-piano-shaped-release") {
            o.piano_shaped_release = true;
            // as for the velocity curves: an unusable named file is an error
            crate::piano::shaped_release::shaped_release_status()?;
        }
        if has("--firmware-piano-resonance-voices") {
            o.piano_resonance_voices = true;
            crate::piano::resonance_voices::resonance_voices_status()?;
        }
        if has("--firmware-velocity-curves") {
            o.velocity_curves = true;
            // a named but unusable OS update file is an error; an unset variable is not (the
            // engine keeps its own curves, D22)
            crate::engine::fw_velocity_curves::velocity_curves_status()?;
        }
        o.master_stage |= has("--firmware-master-stage");
        if has("--legacy-leslie-rotor-period") {
            o.leslie_rotor_period = false;
        }
        if has("--legacy-output-limiter") {
            o.output_limiter = false;
        }
        if has("--legacy-master-volume-step") {
            o.master_volume_smooth = false;
        }
        if has("--legacy-midi-cc") {
            o.midi_cc = false;
        }
        o.master_compressor |= has("--firmware-master-compressor");
        o.piano_key_up |= has("--piano-keyup-fw");
        o.piano_unison |= has("--piano-unison-fw");
        o.piano_stream_edges |= has("--piano-stream-edges");
        o.sustain_hold |= has("--firmware-sustain-hold");
        o.synth_restrike |= has("--firmware-synth-restrike");
        o.pedal_follows_panel |= has("--pedal-follows-panel");
        o.extern_octave |= has("--extern-octave-shift");
        o.piano_type_gating |= has("--piano-type-gating");
        o.piano_pedal_voices |= has("--firmware-piano-pedal-voices");
        if has("--legacy-piano-pedal-voices") {
            o.piano_pedal_voices = false;
        }
        o.pedal_cc64 |= has("--firmware-pedal-cc64");
        if has("--legacy-pedal-cc64") {
            o.pedal_cc64 = false;
        }
        o.control_laws.swell |= has("--firmware-swell-law");
        o.control_laws.volume |= has("--firmware-volume-law");
        if has("--legacy-organ-sustain-pedal") {
            o.legacy_organ_sustain_pedal = true;
        }
        if has("--legacy-volume-law") {
            o.control_laws.volume = false;
        }
        o.control_laws.bend |= has("--firmware-bend-law");
        o.piano_soft_pedal |= has("--firmware-piano-soft-pedal");
        if has("--legacy-piano-soft-pedal") {
            o.piano_soft_pedal = false;
        }
        o.piano_pedal_restrike |= has("--firmware-piano-pedal-restrike");
        if has("--legacy-piano-pedal-restrike") {
            o.piano_pedal_restrike = false;
        }
        o.legacy_vox |= has("--legacy-vox");
        o.legacy_b3 |= has("--legacy-b3");
        o.piano_timbre_gain |= has("--firmware-piano-timbre");
        o.piano_string_res |= has("--firmware-piano-string-res");
        o.salamander_pedal_noise |= has("--salamander-pedal-noise");
        o.classic_pedal_noise |= has("--classic-pedal-noise");
        // An explicit voicing wins over the one a preset chose.
        if has("--salamander-pedal-noise") && !has("--classic-pedal-noise") {
            o.classic_pedal_noise = false;
        }
        o.piano_fx1 |= has("--firmware-piano-fx1");
        o.appendix_cc |= has("--firmware-appendix-cc");
        o.piano_fx1_front |= has("--piano-fx1-front");
        o.organ_drawbar_morph |= has("--organ-drawbar-morph");
        o.piano_chain_scale |= has("--firmware-piano-chain");
        o.piano_smp_ring |= has("--piano-smp-ring");
        o.sample_loop_fw |= has("--sample-loop-fw");
        if has("--legacy-sample-loop") {
            o.sample_loop_fw = false;
        }
        o.sample_string_release |= has("--sample-string-release");
        o.piano_layer_law |= has("--firmware-piano-layer-law");
        if has("--legacy-piano-layer-law") {
            o.piano_layer_law = false;
        }
        o.fx_defaults |= has("--fx-defaults-firmware");
        o.fx_defaults_reset |= has("--fx-defaults-reset-firmware");
        o.fx_defaults_reset7 |= has("--fx-defaults-reset7-firmware");
        o.fx_rate_match |= has("--fx-rate-match");
        if has("--legacy-fx-rate") {
            o.fx_rate_match = false;
        }
        o.fx_idle_skip |= has("--fx-idle-skip");
        o.synth_layer_law |= has("--firmware-synth-layer-law");
        o.zone_transposed_key |= has("--zone-transposed-key");
        o.program_fx_global |= has("--program-fx-global");
        o.program_performance |= has("--program-performance");
        o.firmware_morph |= has("--firmware-morph");
        if has("--legacy-morph") {
            o.firmware_morph = false;
        }
        o.arp_firmware |= has("--arp-firmware") || has("--arp-fw-walk");
        o.arp_firmware_gate |= has("--arp-fw-gate");
        if has("--no-arp-gate") {
            o.arp_firmware_gate = false;
        }
        if has("--legacy-arp") {
            o.arp_firmware = false;
            o.arp_firmware_gate = false;
        }
        if has("--legacy-1khz-tick") {
            o.measured_tick = false;
        }
        if has("--legacy-synth-layer-law") {
            o.synth_layer_law = false;
        }
        o.measured_laws |= has("--measured-laws");
        o.synth_stages |= has("--synth-stages");
        o.synth_fw_resonance |= has("--synth-fw-resonance");
        o.synth_res_smooth |= has("--synth-res-smooth");
        if has("--legacy-synth-res-smooth") {
            o.synth_res_smooth = false;
        }
        if has("--legacy-synth-resonance") {
            o.synth_fw_resonance = false;
        }
        if has("--synth-oracle") {
            o.synth_p = Some(PSpec::Coupled);
            o.synth_unison_weights = true;
        }
        if has("--synth-filter-gain") {
            o.synth_filter_gain = true;
            o.synth_p = Some(PSpec::OracleRows);
        }
        o.synth_stage3 |= has("--synth-stage3");
        o.synth_pure_waves |= has("--synth-pure-waves");
        if has("--legacy-synth-pure-waves") {
            o.synth_pure_waves = false;
        }
        o.synth_knob_words |= has("--synth-knob-words");
        o.synth_fw_cutoff |= has("--synth-fw-cutoff");
        o.synth_fm_unison |= has("--synth-fm-unison");
        o.synth_fw_osc_ctrl |= has("--synth-fw-osc-ctrl");
        o.synth_osc_ctrl_env_velocity |= has("--synth-osc-ctrl-env-velocity");
        o.synth_octave_limit |= has("--synth-octave-limit");
        o.organ_octave_limit |= has("--organ-octave-limit");
        o.piano_octave_limit |= has("--piano-octave-limit");
        o.pipe_velocity |= has("--firmware-pipe-velocity");
        o.b3_chain_swell |= has("--firmware-b3-chain-swell");
        o.synth_arp_range_law |= has("--synth-arp-range-law");
        if has("--legacy-synth-arp-step-law") || has("--legacy-arp") {
            o.synth_arp_step_law = false;
        }
        o.synth_arp_step_law |= has("--synth-arp-step-law");
        o.synth_arp_late_key |= has("--synth-arp-late-key");
        if has("--legacy-synth-arp-late-key") {
            o.synth_arp_late_key = false;
        }
        o.synth_fw_voice_pool |= has("--synth-fw-voice-pool");
        o.synth_mono_return_law |= has("--synth-mono-return-law");
        o.synth_vibrato_law |= has("--synth-vibrato-law");
        if has("--legacy-synth-stage-unison") {
            o.synth_stage_unison = false;
            o.legacy_synth_stage_unison = true;
        }
        o.synth_stage_unison |= has("--synth-stage-unison")
            || crate::render_opts_organ_click::default_with_image(
                o.legacy_synth_stage_unison,
                wave_tables_env,
                || {
                    matches!(
                        crate::synth::load_start_phases(wave_tables_env),
                        Ok(Some(_))
                    )
                },
            )
            .is_some();
        // naming both spellings: the opt-out wins
        if has("--legacy-synth-stage-unison") {
            o.synth_stage_unison = false;
        }
        o.synth_unison_sync |= has("--synth-unison-sync");
        o.synth_drive_filter_off |= has("--synth-drive-filter-off");
        o.synth_filter_2f |= has("--synth-filter-2f");
        o.synth_osc_stage_rate |= has("--synth-osc-stage-rate");
        o.synth_layer_pan |= has("--synth-layer-pan");
        if has("--legacy-synth-layer-pan") {
            o.synth_layer_pan = false;
        }
        o.synth_voice_channels |= has("--synth-voice-channels");
        if o.synth_stage_unison {
            // a named but unusable OS update file is an error, as for the WAVE tables; an unset
            // variable is not (the voices keep the ASSUMED start phases)
            crate::synth::load_start_phases(wave_tables_env)?;
        }
        o.synth_fw_shape |= has("--synth-fw-shape");
        o.synth_osc_env_linear_attack |= has("--synth-osc-env-linear-attack");
        o.synth_fw_rare_waves |= has("--synth-fw-rare-waves");
        o.synth_unison_weights |= has("--synth-unison-weights");
        o.synth_ladder_oversample |= has("--synth-ladder-oversample");
        o.synth_fw_env_law |= has("--synth-fw-env-law");
        o.synth_fw_env_law_ladder |= has("--synth-fw-env-law-ladder");
        if has("--legacy-synth-fw-env-law-ladder") {
            o.synth_fw_env_law_ladder = false;
        }
        o.synth_fw_lfo_law |= has("--synth-fw-lfo-law");
        o.synth_lfo_unipolar |= has("--synth-lfo-unipolar");
        o.synth_lfo_pitch_unipolar |= has("--synth-lfo-pitch-unipolar");
        o.synth_fw_lfo_gen |= has("--synth-fw-lfo-gen");
        o.synth_lfo_clock |= has("--synth-lfo-clock");
        o.synth_filter_drive |= has("--synth-filter-drive");
        if has("--synth-filter-drive") {
            // as for the start phases: a named but unusable OS update file is an error for the
            // explicit flag, an unset variable is not. The default (D1595) does not fail the parse:
            // without a usable table the Ladder24 gain stays 1
            crate::synth::load_ladder_makeup(wave_tables_env)?;
        }
        if has("--legacy-synth-lfo-law") || has("--no-synth-fw-lfo-law") {
            o.synth_fw_lfo_law = false;
        }
        o.synth_ladder_law |= has("--synth-ladder-law");
        o.synth_ladder_rate |= has("--synth-ladder-rate");
        if has("--legacy-synth-ladder-rate") {
            o.synth_ladder_rate = false;
        }
        if has("--legacy-synth-ladder-step") {
            // The exact pole (D363) ignores `fw_ladder_host_rate`, so the pre-D337 stepping only
            // runs with it off.
            o.synth_legacy_ladder_step = true;
            o.synth_ladder_rate = false;
        }
        o.synth_osc_pre_filter |= has("--synth-osc-pre-filter");
        if has("--legacy-synth-osc-pre-filter") {
            o.synth_osc_pre_filter = false;
        }
        if has("--no-synth-ladder-law") || has("--legacy-synth-ladder-law") {
            o.synth_ladder_law = false;
        }
        o.synth_fw_adr_law |= has("--synth-fw-adr-law");
        o.synth_noise_row_oracle |= has("--synth-noise-row-oracle");
        o.synth_settled_rates |= has("--synth-settled-rates");
        o.synth_osc_env_morph |= has("--synth-osc-env-morph");
        if has("--legacy-synth-osc-env-morph") {
            o.synth_osc_env_morph = false;
        }
        if let Some(v) = value("--synth-unison-gain") {
            let u: f32 = v
                .parse()
                .map_err(|_| format!("--synth-unison-gain needs a number, got {v:?}"))?;
            if !(0.05..=8.0).contains(&u) {
                return Err(format!("--synth-unison-gain {u} outside 0.05..8"));
            }
            o.synth_unison_gain_milli = Some((u * 1000.0).round() as u16);
        }
        if let Some(v) = value("--synth-filter-law") {
            let u: f32 = v
                .parse()
                .map_err(|_| format!("--synth-filter-law needs a number, got {v:?}"))?;
            if !(0.05..=20.0).contains(&u) {
                return Err(format!("--synth-filter-law {u} outside 0.05..20"));
            }
            o.synth_filter_law_milli = Some((u * 1000.0).round() as u16);
        }
        if has("--synth-fw-filter") {
            // The firmware filter chain as measured: one nominal cutoff for every type at the
            // `2 F` stage unit, the settled resonance position, the modelled stages
            // (`docs/research/synth-filter-links.md`). An explicit `--synth-filter-law` wins.
            o.synth_filter_law_milli
                .get_or_insert(SYNTH_FW_FILTER_UNIT_MILLI);
            // D276: the shortcut was scored (D121, 3.36 against 2.18) with the pole-matching ladder
            // path and the unit 1.0147, so it keeps that path; `--synth-ladder-law` joins it.
            if !has("--synth-ladder-law") {
                o.synth_ladder_law = false;
            }
        }
        if let Some(v) = value("--synth-super-lp24") {
            let u: f32 = v
                .parse()
                .map_err(|_| format!("--synth-super-lp24 needs a number, got {v:?}"))?;
            if !(0.05..=20.0).contains(&u) {
                return Err(format!("--synth-super-lp24 {u} outside 0.05..20"));
            }
            o.synth_super_lp24_milli = Some((u * 1000.0).round() as u16);
        }
        o.synth_knob_laws |= has("--synth-knob-laws");
        o.synth_wave_bank |= has("--synth-wave-bank");
        o.synth_fw_fm |= has("--synth-fw-fm");
        o.synth_fm_phases |= has("--synth-fm-phases");
        if has("--no-synth-fw-fm") {
            o.synth_fw_fm = false;
        }
        // the 46 tables come from the user's own OS image (never committed, D22): by the flag, or by
        // default when `NS4_WAVE_TABLES` names the image (placeholder everywhere else)
        let env_tables = crate::render_opts_wave::default_tables_path(
            value("--synth-wave-tables").is_some(),
            has("--no-synth-wave-bank"),
            wave_tables_env,
        );
        let tables_path = value("--synth-wave-tables")
            .map(std::path::PathBuf::from)
            .or(env_tables);
        if let Some(path) = tables_path {
            o.synth_wave_bank = true;
            crate::synth::prepare_wave_bank();
            let boot = crate::synth::boot_tables();
            let t = crate::synth::tables_from_file(&path, boot)?;
            crate::synth::install_wave_tables(t);
        }
        if has("--no-synth-wave-bank") {
            o.synth_wave_bank = false;
        }
        if has("--no-synth-stages") {
            o.synth_stages = false;
        }
        if has("--no-synth-knob-laws") {
            o.synth_knob_laws = false;
        }
        if let Some(v) = value("--sample-kernel") {
            o.sample_kernel_key = parse_sample_kernel(v)?;
        }
        if has("--legacy-sample-pitch") {
            o.sample_pitch_fw = false;
        }
        if let Some(v) = value("--sample-pitch") {
            o.sample_pitch_fw = parse_sample_pitch(v)?;
        }
        o.sample_unison_fw |= has("--sample-unison-fw");
        o.sample_slots_fw |= has("--sample-octave-slots-fw");
        o.sample_deemphasis |= has("--sample-deemphasis");
        o.sample_map_gain |= has("--sample-map-gain");
        o.firmware_routing |= has("--firmware-routing");
        if has("--legacy-routing") {
            o.firmware_routing = false;
        }
        if has("--legacy-pump") {
            o.legacy_pump = true;
        }
        // Opt-in refinements of two firmware ports (D186, D187); see `FirmwareFx`.
        o.fx.compressor_row |= has("--compressor-row");
        if has("--legacy-compressor-row") {
            o.fx.compressor_row = false;
        }
        // D325: the firmware LP24 / HP24 pair is on in the engine default; `--legacy-lp24` restores
        // the engine's biquad pairs.
        if has("--legacy-lp24") {
            o.fx.lp24 = false;
        }
        o.fx.mod1_unit_calls |= has("--mod1-unit-calls");
        o.fx.eq_synth_words |= has("--eq-synth-words");
        o.fx.compressor_first |= has("--fx-compressor-first");
        // D380: the verified Mod 1 / Mod 2 laws are on in the engine default; `--legacy-mod-fx-laws`
        // restores the pre-D314 coefficients. The opt-in spelling `--mod-fx-laws` stays accepted.
        o.fx.mod_fx_laws |= has("--mod-fx-laws");
        if has("--legacy-mod-fx-laws") {
            o.fx.mod_fx_laws = false;
        }
        o.fx.pump_clock_kbd_restart |= has("--pump-clock-kbd-restart");
        o.fx.compressor_limiter |= has("--fx-compressor-limiter");
        o.fx.delay_line |= has("--fx-delay-line");
        o.fx.delay_fb_type_words |= has("--fx-delay-fb-type-words");
        o.fx.delay_bus_scale |= has("--fx-delay-bus-scale");
        o.fx.wah_ped_rest |= has("--fx-wah-ped-rest");
        o.fx.pump_ped |= has("--fx-pump-ped");
        if has("--legacy-pump-pedal") {
            o.fx.pump_ped = false;
        }
        o.fx.delay_time_fade |= has("--fx-delay-time-fade");
        o.fx.delay_fb_unit_rate |= has("--fx-delay-fb-rate");
        if has(crate::render_opts_synth_cab::FLAG) {
            crate::render_opts_synth_cab::check(wave_tables_env)?;
            o.fx.synth_cab = true;
        }
        o.fx.delay_analog_fw |= has("--fx-delay-analog");
        o.fx.to_rotary_no_drive |= has("--fx-to-rotary-bypass");
        // D1208: the firmware clean drive is the default; the opt-out restores the `tanh` drive.
        // `--fx-clean-drive` stays accepted.
        o.fx.clean_drive |= has("--fx-clean-drive");
        if has("--legacy-clean-drive") {
            o.fx.clean_drive = false;
        }
        o.fx.delay_loop_latency |= has("--fx-delay-loop-latency");
        o.fx.mod1_clock |= has("--fx-mod1-clock");
        o.fx.mod2_fw_rate |= has("--fx-mod2-fw-rate");
        o.fx.mod2_variation_words |= has("--fx-mod2-variation-words");
        o.fx.mod2_unit_words |= has("--fx-mod2-unit-words");
        o.fx.reverb_sharc_bounds |= has("--fx-reverb-sharc-bounds");
        o.apply_fx_flip_args(args);
        o.apply_flip_args(args);
        o.apply_ported_args(args);
        o.apply_reverb_words_args(args);
        o.apply_verified_args(args);
        o.apply_batch2_args(args);
        o.apply_level_args(args);
        // D1913: the 40 bit CHOR variation is on in the engine default; `--legacy-chorus-ext40`
        // restores the f32 port. The opt-in spelling `--chorus-ext40` stays accepted.
        o.fx.chorus_ext40 |= has("--chorus-ext40");
        if has("--legacy-chorus-ext40") {
            o.fx.chorus_ext40 = false;
        }
        if let Some(v) = value("--amp-path") {
            o.amp_path = Some(parse_amp_path(v)?);
        }
        if let Some(v) = value("--rotary-drive") {
            o.rotary_drive = parse_rotary_drive(v)?;
        }
        if let Some(v) = value("--organ-level") {
            o.organ_level = parse_organ_level(v)?;
        }
        if let Some(v) = value("--leslie") {
            o.leslie_firmware = match v {
                "firmware" => true,
                "engine" => false,
                _ => return Err(format!("invalid --leslie '{v}' (firmware|engine)")),
            };
        }
        if let Some(v) = value("--leslie-bus") {
            o.leslie_bus = match v {
                "firmware" => true,
                "engine" => false,
                _ => return Err(format!("invalid --leslie-bus '{v}' (firmware|engine)")),
            };
        }
        if let Some(v) = value("--leslie-ring") {
            o.leslie_ring = parse_leslie_ring(v)?;
        }
        if let Some(v) = value("--leslie-drive") {
            o.leslie_drive = match v {
                "program" => true,
                "boot" => false,
                _ => return Err(format!("invalid --leslie-drive '{v}' (boot|program)")),
            };
        }
        if let Some(v) = value("--rotary-cabinet") {
            o.rotary_cabinet = match v {
                "on" => true,
                "off" => false,
                _ => return Err(format!("invalid --rotary-cabinet '{v}' (on|off)")),
            };
        }
        if let Some(v) = value("--leslie-gain-db") {
            let db: f32 = v
                .parse()
                .map_err(|_| format!("invalid --leslie-gain-db '{v}'"))?;
            o.leslie_gain_mdb = (db * 1000.0).round() as i32;
        }
        if let Some(v) = value("--synth-shape") {
            let x: f32 = v
                .parse()
                .map_err(|_| format!("invalid --synth-shape '{v}'"))?;
            o.synth_shape_milli = Some((x.clamp(0.0, 1.0) * 1000.0).round() as u16);
        }
        if let Some(v) = value("--synth-p") {
            o.synth_p = if v.eq_ignore_ascii_case("off") {
                None
            } else {
                Some(PSpec::parse(v)?)
            };
        }
        Ok(o)
    }

    /// Switches the selected paths on (identical to the individual `apply_*` calls render-patch
    /// used before this struct existed).
    pub fn apply_to(&self, engine: &mut Stage4Engine) {
        apply_firmware_options(engine, self.tone_source, self.filter_engine, false);
        // On in the engine default: `--legacy-reverb-f32` has to switch it off, on the shared
        // reverb too.
        engine.set_reverb_format(self.fx.reverb_f32);
        for c in engine.fx_chains.iter_mut() {
            c.firmware_fx.merge_on(&self.fx);
            // On in the engine default (D1314): the opt-outs have to switch them off.
            crate::render_opts_ported::write(&self.fx, &mut c.firmware_fx);
            // On in the engine default (D1314b): before `apply_mod1_clock` reads them.
            crate::render_opts_verified::write(&self.fx, &mut c.firmware_fx);
            // On in the engine default (flip batch 2): the opt-outs have to switch them off.
            crate::render_opts_batch2::write(&self.fx, &mut c.firmware_fx);
            c.apply_mod1_clock();
            // On in the engine default (D187): `--legacy-compressor-row` has to switch it off.
            c.firmware_fx.compressor_row = self.fx.compressor_row;
            // On in the engine default (D325): `--legacy-lp24` and `--legacy-fx-ports` switch it off.
            c.firmware_fx.lp24 = self.fx.lp24;
            // On in the engine default (D380): `--legacy-mod-fx-laws` has to switch it off.
            c.firmware_fx.mod_fx_laws = self.fx.mod_fx_laws;
            // On in the engine default (D1913): `--legacy-chorus-ext40` has to switch it off.
            c.firmware_fx.chorus_ext40 = self.fx.chorus_ext40;
            // On in the engine default (D1792): `--legacy-pump-pedal` has to switch it off.
            c.firmware_fx.pump_ped = self.fx.pump_ped;
            // On in the engine default (D1208): `--legacy-clean-drive` has to switch it off.
            c.firmware_fx.clean_drive = self.fx.clean_drive;
            // On in the engine default (D1152): `--legacy-delay-fb-filter` has to switch it off.
            crate::render_opts_fx_flips::write(&self.fx, &mut c.firmware_fx);
            // On in the engine default: `--legacy-reverb-ring-words` has to switch it off.
            crate::render_opts_reverb::write(&self.fx, &mut c.firmware_fx);
            // The parity ports are on in the engine default (D163, D173), so the opt-outs
            // (`--legacy-fx-ports`, `--legacy-mod2`) have to switch them off.
            if self.legacy_pump {
                c.firmware_fx.pump = false;
            }
            // The reverb ports are on in the engine default since D410, so `--legacy-reverb`
            // (and `--legacy-all`, `--legacy-fx-ports`) have to switch them off too.
            for name in crate::fx::FX_PORT_NAMES {
                if let Some(dst) = c.firmware_fx.port_mut(name) {
                    *dst = self.fx.port(name);
                }
            }
        }
        // a program loaded before the options still rests its PED wah at the Rate knob
        if self.fx.wah_ped_rest {
            engine.route_wah_pedal();
        }
        apply_piano_level(engine, self.piano_firmware_level);
        engine.piano_a.firmware_bus_scale = self.piano_bus_scale;
        engine.piano_b.firmware_bus_scale = self.piano_bus_scale;
        engine.firmware_program_transpose = self.program_transpose;
        engine.pedals.triple.tap.legacy = !self.tap_tempo;
        engine.pedals.legacy_gain = !self.pedal_gain_law;
        engine.piano_a.firmware_touch = self.piano_touch;
        engine.piano_b.firmware_touch = self.piano_touch;
        engine.piano_a.firmware_slew = self.piano_slew;
        engine.piano_b.firmware_slew = self.piano_slew;
        engine.piano_a.firmware_dyn_comp = self.piano_dyn_comp;
        engine.piano_b.firmware_dyn_comp = self.piano_dyn_comp;
        crate::render_opts_piano_laws::apply_piano_laws(engine, self);
        engine.set_firmware_velocity_curves(self.velocity_curves);
        engine.master_bus.firmware_output = self.master_stage;
        engine.master_bus.limiter = self.output_limiter;
        engine.set_master_volume_smooth(self.master_volume_smooth);
        engine.firmware_midi_cc = self.midi_cc;
        engine
            .master_bus
            .set_firmware_compressor_follow(self.master_compressor);
        engine.piano_a.firmware_key_up = self.piano_key_up;
        engine.piano_b.firmware_key_up = self.piano_key_up;
        engine.piano_a.firmware_hold_decay = self.piano_hold_decay;
        engine.piano_b.firmware_hold_decay = self.piano_hold_decay;
        engine.piano_a.firmware_unison = self.piano_unison;
        engine.piano_b.firmware_unison = self.piano_unison;
        crate::render_opts_piano_edges::apply_piano_stream_edges(engine, self.piano_stream_edges);
        engine.piano_a.firmware_top_undamped = self.piano_top_undamped;
        engine.piano_b.firmware_top_undamped = self.piano_top_undamped;
        crate::render_opts_pedal_hold::apply_pedal_hold(
            engine,
            self.sustain_hold,
            self.synth_restrike,
            self.pedal_follows_panel,
        );
        engine.extern_out.panel_octave = self.extern_octave;
        engine.piano_a.type_gating = self.piano_type_gating;
        engine.piano_b.type_gating = self.piano_type_gating;
        engine.piano_a.firmware_pedal_voices = self.piano_pedal_voices;
        engine.piano_b.firmware_pedal_voices = self.piano_pedal_voices;
        engine.piano_a.firmware_soft_pedal = self.piano_soft_pedal;
        engine.piano_b.firmware_soft_pedal = self.piano_soft_pedal;
        engine.firmware_cc64 = self.pedal_cc64;
        engine.control_laws = self.control_laws;
        engine.refresh_pedal_routing();
        engine.piano_a.firmware_pedal_restrike = self.piano_pedal_restrike;
        engine.piano_b.firmware_pedal_restrike = self.piano_pedal_restrike;
        engine.organ_a.legacy_vox = self.legacy_vox;
        engine.organ_b.legacy_vox = self.legacy_vox;
        engine.organ_a.legacy_b3 = self.legacy_b3;
        engine.organ_b.legacy_b3 = self.legacy_b3;
        engine
            .piano_a
            .set_firmware_piano_timbre(self.piano_timbre_gain);
        engine
            .piano_b
            .set_firmware_piano_timbre(self.piano_timbre_gain);
        engine.piano_a.firmware_string_res = self.piano_string_res;
        engine.piano_b.firmware_string_res = self.piano_string_res;
        engine
            .piano_a
            .set_salamander_pedal_noise(self.salamander_pedal_noise && !self.classic_pedal_noise);
        engine
            .piano_b
            .set_salamander_pedal_noise(self.salamander_pedal_noise && !self.classic_pedal_noise);
        engine
            .piano_a
            .set_classic_pedal_noise(self.classic_pedal_noise);
        engine
            .piano_b
            .set_classic_pedal_noise(self.classic_pedal_noise);
        engine.piano_a.receiver_chain_scale = self.piano_chain_scale || self.piano_fx1;
        engine.piano_b.receiver_chain_scale = self.piano_chain_scale || self.piano_fx1;
        crate::render_opts_piano_fx1::apply_piano_fx1(engine, self.piano_fx1);
        engine.appendix_midi_cc = self.appendix_cc;
        crate::render_opts_piano_fx1::apply_piano_fx1_front(engine, self.piano_fx1_front);
        engine.organ_drawbar_morph = self.organ_drawbar_morph;
        crate::render_opts_piano_ring::apply_piano_smp_ring(engine, self.piano_smp_ring);
        crate::render_opts_sample_loop::apply_sample_loop(engine, self.sample_loop_fw);
        crate::render_opts_sample_eq::apply_sample_voice_eq(engine, self.sample_voice_eq);
        crate::render_opts_sample_vel::apply_sample_vel_filter(engine, self.sample_vel_filter);
        crate::render_opts_string_release::apply_string_release(engine, self.sample_string_release);
        engine.piano_a.firmware_layer_law = self.piano_layer_law;
        engine.piano_b.firmware_layer_law = self.piano_layer_law;
        engine.synth_layer_law = self.synth_layer_law;
        crate::render_opts_tick::apply_measured_tick(engine, self.measured_tick);
        apply_synth_sustain(engine, self.synth_sustain_pedal);
        engine.set_organ_sustain_program(!self.legacy_organ_sustain_pedal);
        engine.zone_transposed_key = self.zone_transposed_key;
        engine.set_program_fx_global(self.program_fx_global);
        engine.set_program_performance(self.program_performance);
        engine.set_synth_pstick_law(self.synth_pstick_law);
        engine.set_program_kb_hold(self.program_kb_hold);
        engine.set_program_extern(self.program_extern);
        engine.firmware_morph = self.firmware_morph;
        crate::render_opts_arp::apply_arp_firmware(
            engine,
            self.arp_firmware,
            self.arp_firmware_gate,
        );
        crate::render_opts_fx_defaults::apply_fx_defaults(
            engine,
            self.fx_defaults,
            self.fx_defaults_reset,
            self.fx_defaults_reset7,
        );
        crate::render_opts_fx_rate::apply_fx_rate_match(engine, self.fx_rate_match);
        crate::render_opts_fx_rate::apply_fx_idle_skip(engine, self.fx_idle_skip);
        let wave_tables_env = std::env::var(crate::render_opts_wave::WAVE_TABLES_ENV).ok();
        crate::render_opts_synth_cab::apply(engine, self.fx.synth_cab, wave_tables_env.as_deref());
        crate::piano::timbre_filter::apply(
            engine,
            self.piano_timbre_gain,
            wave_tables_env.as_deref(),
        );
        if self.synth_stage_unison {
            let env = std::env::var(crate::render_opts_wave::WAVE_TABLES_ENV).ok();
            crate::synth::attach_start_phases(engine, env.as_deref());
        }
        if self.synth_filter_drive {
            let env = std::env::var(crate::render_opts_wave::WAVE_TABLES_ENV).ok();
            crate::synth::attach_ladder_makeup(engine, env.as_deref());
        }
        apply_b3_tail(engine, self.b3_tail);
        crate::render_opts_organ_click::apply_organ_key_click(engine, self.organ_key_click);
        crate::render_opts_organ_click::apply_b3_wheel_law(engine, self.b3_wheel_law);
        crate::render_opts_organ_click::apply_b3_key_weights(engine, self.b3_key_weights);
        apply_pipe_steps(engine, self.pipe_steps);
        crate::render_opts_organ_click::apply_b3_percussion_weights(
            engine,
            self.b3_percussion_weights,
        );
        crate::render_opts_organ_click::apply_vox_vibrato(engine, self.vox_vibrato_program);
        crate::render_opts_organ_click::apply_leslie_program_fields(
            engine,
            self.leslie_program_fields,
        );
        crate::render_opts_organ_click::apply_vox_key_queue(engine, self.vox_key_queue);
        apply_farfisa_processor(engine, self.farfisa_processor);
        apply_b3_bass_exact(engine, self.b3_bass_exact);
        apply_b3_bass_leak(engine, self.b3_bass_leak);
        apply_percussion_b3_only(engine, self.percussion_b3_only);
        apply_b3_percussion_soft_dry(engine, self.b3_percussion_soft_dry);
        apply_b3_top_fold(engine, self.b3_top_fold);
        apply_leslie_rotor_period(engine, self.leslie_rotor_period);
        crate::render_opts_organ_click::apply_b3_weight_step(engine, self.b3_weight_step);
        crate::render_opts_organ_click::apply_pipe_key_click(engine, self.pipe_key_click);
        apply_b3_bass_processor(engine, self.b3_bass_processor);
        apply_b3_percussion_gain(engine, self.b3_percussion_gain);
        apply_b3_percussion_envelope(engine, self.b3_percussion_envelope);
        apply_b3_processor_fast(engine, self.b3_processor_fast);
        apply_b3_voice_alloc(engine, self.b3_voice_alloc);
        apply_b3_scanner(engine, self.b3_scanner);
        apply_b3_scanner_only(engine, self.b3_scanner_only);
        apply_farfisa_vibrato(engine, self.farfisa_vibrato);
        apply_pipe_vibrato(engine, self.pipe_vibrato);
        crate::render_opts_organ_click::apply_pipe2_wave(engine, self.pipe2_wave);
        apply_b3_processor(engine, self.b3_processor);
        apply_leslie_firmware_ring(
            engine,
            self.leslie_firmware,
            self.leslie_gain_mdb as f32 / 1000.0,
            self.leslie_ring,
        );
        for organ in [&mut engine.organ_a, &mut engine.organ_b] {
            organ.leslie_fw_drive = self.leslie_drive;
        }
        if self.leslie_bus {
            self.set_leslie_bus(engine);
        }
        self.set_rotary_cabinet(engine);
        apply_synth_chain(engine, self.synth_chain);
        self.set_shape(engine);
        self.set_p_block(engine);
        self.set_stages(engine);
        self.set_sample_kernel(engine);
        if self.measured_laws {
            self.set_measured_laws(engine);
        }
        if self.firmware_routing {
            engine.set_firmware_routing(FirmwareRouting::On);
        }
        apply_amp_path(engine, self.amp_path);
        self.set_rotary(engine);
        self.set_organ_level(engine);
    }

    /// Sets the opt-in rotary cabinet on both organ layers (the TO ROTARY bus mirrors it from
    /// `organ_a` each block). The filter is a plain value: no allocation.
    fn set_rotary_cabinet(&self, engine: &mut Stage4Engine) {
        for organ in [&mut engine.organ_a, &mut engine.organ_b] {
            // Keep the filter history while the option stays on: re-applying options mid-play
            // must not restart the cabinet.
            if !self.rotary_cabinet {
                organ.rotary_cabinet = None;
            } else if organ.rotary_cabinet.is_none() {
                organ.rotary_cabinet = Some(crate::organ::rotary_cabinet::RotaryCabinet::new(
                    organ.sample_rate,
                ));
            }
        }
    }

    /// Sets every path to exactly this value, including back to the engine default. Runs on
    /// the audio thread between blocks; `set_b3_tail` rebuilds the wheel tables (setup-time cost),
    /// the other switches are plain field writes.
    pub fn apply_exact(&self, engine: &mut Stage4Engine) {
        let tone = self.tone_source.unwrap_or(ToneWheelSource::ModelDefault);
        let filter = self.filter_engine.unwrap_or(FilterEngine::Zdf);
        engine.pedals.triple.tap.legacy = !self.tap_tempo;
        engine.pedals.legacy_gain = !self.pedal_gain_law;
        let chain = self.synth_chain.unwrap_or(SynthChain::FirmwareStrip);
        engine.organ_a.tonewheel_source = tone;
        engine.organ_b.tonewheel_source = tone;
        for s in [
            &mut engine.synth_a,
            &mut engine.synth_b,
            &mut engine.synth_c,
        ] {
            s.filter_engine = filter;
            s.chain = chain;
        }
        let mut fx = self.fx;
        if let Some(amp) = self.amp_path {
            fx.amp = amp;
        }
        if self.legacy_pump {
            fx.pump = false;
        }
        for c in engine.fx_chains.iter_mut() {
            c.firmware_fx = fx;
            // after a program load: take its Mod 1 clock division, or drop it
            c.apply_mod1_clock();
        }
        engine.set_reverb_format(fx.reverb_f32);
        engine.piano_a.firmware_velocity_level = self.piano_firmware_level;
        engine.piano_b.firmware_velocity_level = self.piano_firmware_level;
        engine.piano_a.firmware_bus_scale = self.piano_bus_scale;
        engine.piano_b.firmware_bus_scale = self.piano_bus_scale;
        engine.piano_a.firmware_touch = self.piano_touch;
        engine.piano_b.firmware_touch = self.piano_touch;
        engine.piano_a.firmware_slew = self.piano_slew;
        engine.piano_b.firmware_slew = self.piano_slew;
        engine.piano_a.firmware_dyn_comp = self.piano_dyn_comp;
        engine.piano_b.firmware_dyn_comp = self.piano_dyn_comp;
        crate::render_opts_piano_laws::apply_piano_laws(engine, self);
        engine.set_firmware_velocity_curves(self.velocity_curves);
        engine.master_bus.firmware_output = self.master_stage;
        engine.master_bus.limiter = self.output_limiter;
        engine.set_master_volume_smooth(self.master_volume_smooth);
        engine.firmware_midi_cc = self.midi_cc;
        engine
            .master_bus
            .set_firmware_compressor_follow(self.master_compressor);
        engine.piano_a.firmware_key_up = self.piano_key_up;
        engine.piano_b.firmware_key_up = self.piano_key_up;
        engine.piano_a.firmware_hold_decay = self.piano_hold_decay;
        engine.piano_b.firmware_hold_decay = self.piano_hold_decay;
        engine.piano_a.firmware_unison = self.piano_unison;
        engine.piano_b.firmware_unison = self.piano_unison;
        crate::render_opts_piano_edges::apply_piano_stream_edges(engine, self.piano_stream_edges);
        engine.piano_a.firmware_top_undamped = self.piano_top_undamped;
        engine.piano_b.firmware_top_undamped = self.piano_top_undamped;
        crate::render_opts_pedal_hold::apply_pedal_hold(
            engine,
            self.sustain_hold,
            self.synth_restrike,
            self.pedal_follows_panel,
        );
        engine.extern_out.panel_octave = self.extern_octave;
        engine.piano_a.type_gating = self.piano_type_gating;
        engine.piano_b.type_gating = self.piano_type_gating;
        engine.piano_a.firmware_pedal_voices = self.piano_pedal_voices;
        engine.piano_b.firmware_pedal_voices = self.piano_pedal_voices;
        engine.piano_a.firmware_soft_pedal = self.piano_soft_pedal;
        engine.piano_b.firmware_soft_pedal = self.piano_soft_pedal;
        engine.firmware_cc64 = self.pedal_cc64;
        engine.control_laws = self.control_laws;
        engine.refresh_pedal_routing();
        engine.piano_a.firmware_pedal_restrike = self.piano_pedal_restrike;
        engine.piano_b.firmware_pedal_restrike = self.piano_pedal_restrike;
        engine.organ_a.legacy_vox = self.legacy_vox;
        engine.organ_b.legacy_vox = self.legacy_vox;
        engine.organ_a.legacy_b3 = self.legacy_b3;
        engine.organ_b.legacy_b3 = self.legacy_b3;
        engine
            .piano_a
            .set_firmware_piano_timbre(self.piano_timbre_gain);
        engine
            .piano_b
            .set_firmware_piano_timbre(self.piano_timbre_gain);
        engine.piano_a.firmware_string_res = self.piano_string_res;
        engine.piano_b.firmware_string_res = self.piano_string_res;
        engine
            .piano_a
            .set_salamander_pedal_noise(self.salamander_pedal_noise && !self.classic_pedal_noise);
        engine
            .piano_b
            .set_salamander_pedal_noise(self.salamander_pedal_noise && !self.classic_pedal_noise);
        engine
            .piano_a
            .set_classic_pedal_noise(self.classic_pedal_noise);
        engine
            .piano_b
            .set_classic_pedal_noise(self.classic_pedal_noise);
        engine.piano_a.receiver_chain_scale = self.piano_chain_scale || self.piano_fx1;
        engine.piano_b.receiver_chain_scale = self.piano_chain_scale || self.piano_fx1;
        crate::render_opts_piano_fx1::apply_piano_fx1(engine, self.piano_fx1);
        engine.appendix_midi_cc = self.appendix_cc;
        crate::render_opts_piano_fx1::apply_piano_fx1_front(engine, self.piano_fx1_front);
        engine.organ_drawbar_morph = self.organ_drawbar_morph;
        crate::render_opts_piano_ring::apply_piano_smp_ring(engine, self.piano_smp_ring);
        crate::render_opts_sample_loop::apply_sample_loop(engine, self.sample_loop_fw);
        crate::render_opts_sample_eq::apply_sample_voice_eq(engine, self.sample_voice_eq);
        crate::render_opts_sample_vel::apply_sample_vel_filter(engine, self.sample_vel_filter);
        crate::render_opts_string_release::apply_string_release(engine, self.sample_string_release);
        engine.piano_a.firmware_layer_law = self.piano_layer_law;
        engine.piano_b.firmware_layer_law = self.piano_layer_law;
        engine.synth_layer_law = self.synth_layer_law;
        crate::render_opts_tick::apply_measured_tick(engine, self.measured_tick);
        apply_synth_sustain(engine, self.synth_sustain_pedal);
        engine.set_organ_sustain_program(!self.legacy_organ_sustain_pedal);
        engine.zone_transposed_key = self.zone_transposed_key;
        engine.set_program_fx_global(self.program_fx_global);
        engine.set_program_performance(self.program_performance);
        engine.set_synth_pstick_law(self.synth_pstick_law);
        engine.set_program_kb_hold(self.program_kb_hold);
        engine.set_program_extern(self.program_extern);
        engine.firmware_morph = self.firmware_morph;
        crate::render_opts_arp::apply_arp_firmware(
            engine,
            self.arp_firmware,
            self.arp_firmware_gate,
        );
        crate::render_opts_fx_defaults::apply_fx_defaults(
            engine,
            self.fx_defaults,
            self.fx_defaults_reset,
            self.fx_defaults_reset7,
        );
        crate::render_opts_fx_rate::apply_fx_rate_match(engine, self.fx_rate_match);
        crate::render_opts_fx_rate::apply_fx_idle_skip(engine, self.fx_idle_skip);
        self.set_rotary(engine);
        let bass = self.b3_bass_processor == Some(true);
        // without an OS update file the stage is not built and nothing replaces the tail (D128)
        let b3 = self.b3_processor == Some(true);
        // a reserved engine answers from what it holds (audio thread, D1200)
        let stage = (bass || b3) && engine.organ_a.b3_stage_image_available();
        apply_b3_tail(engine, Some(!stage && self.b3_tail.unwrap_or(true)));
        crate::render_opts_organ_click::apply_organ_key_click(
            engine,
            Some(self.organ_key_click.unwrap_or(true)),
        );
        crate::render_opts_organ_click::apply_b3_wheel_law(
            engine,
            Some(self.b3_wheel_law.unwrap_or(false)),
        );
        crate::render_opts_organ_click::apply_b3_key_weights(
            engine,
            Some(self.b3_key_weights.unwrap_or(false)),
        );
        apply_pipe_steps(engine, Some(self.pipe_steps.unwrap_or(false)));
        crate::render_opts_organ_click::apply_b3_percussion_weights(
            engine,
            Some(self.b3_percussion_weights.unwrap_or(false)),
        );
        crate::render_opts_organ_click::apply_vox_vibrato(
            engine,
            Some(self.vox_vibrato_program.unwrap_or(false)),
        );
        crate::render_opts_organ_click::apply_leslie_program_fields(
            engine,
            Some(self.leslie_program_fields.unwrap_or(false)),
        );
        crate::render_opts_organ_click::apply_vox_key_queue(
            engine,
            Some(self.vox_key_queue.unwrap_or(true)),
        );
        apply_b3_bass_exact(engine, self.b3_bass_exact);
        apply_b3_bass_leak(engine, Some(self.b3_bass_leak.unwrap_or(false)));
        apply_percussion_b3_only(engine, Some(self.percussion_b3_only == Some(true)));
        apply_b3_percussion_soft_dry(engine, self.b3_percussion_soft_dry);
        apply_b3_top_fold(engine, self.b3_top_fold);
        apply_leslie_rotor_period(engine, self.leslie_rotor_period);
        crate::render_opts_organ_click::apply_b3_weight_step(engine, self.b3_weight_step);
        crate::render_opts_organ_click::apply_pipe_key_click(
            engine,
            Some(self.pipe_key_click.unwrap_or(true)),
        );
        apply_b3_processor_fast(engine, self.b3_processor_fast);
        apply_b3_voice_alloc(engine, Some(self.b3_voice_alloc.unwrap_or(false)));
        apply_b3_scanner(engine, Some(self.b3_scanner.unwrap_or(false)));
        apply_b3_scanner_only(engine, Some(self.b3_scanner_only.unwrap_or(false)));
        apply_farfisa_vibrato(engine, Some(self.farfisa_vibrato.unwrap_or(false)));
        apply_pipe_vibrato(engine, Some(self.pipe_vibrato.unwrap_or(false)));
        crate::render_opts_organ_click::apply_pipe2_wave(
            engine,
            Some(self.pipe2_wave.unwrap_or(false)),
        );
        for organ in [&mut engine.organ_a, &mut engine.organ_b] {
            if organ.b3_bass_processor_on() != bass {
                organ.set_b3_bass_processor(bass);
            }
            if organ.b3_processor_on() != b3 {
                organ.set_b3_processor(b3);
            }
        }
        self.set_measured_laws(engine);
        engine.set_firmware_routing(if self.firmware_routing {
            FirmwareRouting::On
        } else {
            FirmwareRouting::Off
        });
        self.set_shape(engine);
        self.set_p_block(engine);
        self.set_stages(engine);
        self.set_sample_kernel(engine);
        self.set_organ_level(engine);
        self.set_leslie(engine);
        self.set_rotary_cabinet(engine);
        for organ in [&mut engine.organ_a, &mut engine.organ_b] {
            organ.set_farfisa_processor(self.farfisa_processor == Some(true));
        }
        apply_b3_percussion_gain(engine, Some(self.b3_percussion_gain == Some(true)));
        apply_b3_percussion_envelope(engine, Some(self.b3_percussion_envelope == Some(true)));
    }

    /// Firmware Leslie on both organ layers and on the `TO ROTARY` bus, each by its own switch, or
    /// back to the engine rotary. A processor starts from the boot state when it is switched on or
    /// its ring behaviour changes, so repeated identical commands keep the rotor state. A reserved
    /// engine re-initialises its parked processor; otherwise one is built here (D483).
    fn set_leslie(&self, engine: &mut Stage4Engine) {
        let [a, b, bus] = engine.leslie_units();
        self.set_leslie_unit(a, self.leslie_firmware);
        self.set_leslie_unit(b, self.leslie_firmware);
        self.set_leslie_unit(bus, self.leslie_bus);
    }

    /// The `TO ROTARY` bus alone (`apply_to`, which only switches paths on).
    fn set_leslie_bus(&self, engine: &mut Stage4Engine) {
        let [_, _, bus] = engine.leslie_units();
        self.set_leslie_unit(bus, self.leslie_bus);
    }

    fn set_leslie_unit(
        &self,
        (organ, parked): (&mut OrganLayer, &mut Option<Box<crate::fx::FwLeslie>>),
        on: bool,
    ) {
        if !on {
            if let Some(leslie) = organ.leslie_fw.take() {
                *parked = Some(leslie);
            }
            organ.leslie_gain = 1.0;
            return;
        }
        if organ.leslie_fw.as_ref().map(|l| l.ring()) != Some(self.leslie_ring) {
            let built = organ.leslie_fw.take().or_else(|| parked.take());
            organ.leslie_fw = Some(match built {
                Some(mut leslie) => {
                    leslie.reset(self.leslie_ring);
                    leslie
                }
                None => Box::new(new_leslie(self.leslie_ring)),
            });
        }
        organ.leslie_gain = 10f32.powf(self.leslie_gain_mdb as f32 / 20_000.0);
        organ.leslie_fw_drive = self.leslie_drive;
    }

    fn set_organ_level(&self, engine: &mut Stage4Engine) {
        engine.organ_a.output_level = self.organ_level;
        engine.organ_b.output_level = self.organ_level;
    }

    fn set_rotary(&self, engine: &mut Stage4Engine) {
        for organ in [&mut engine.organ_a, &mut engine.organ_b] {
            organ.rotary_drive_unity = self.rotary_drive == RotaryDrive::Unity;
            organ.rotary_drive_scaled = self.rotary_drive == RotaryDrive::Scaled;
        }
    }

    fn set_shape(&self, engine: &mut Stage4Engine) {
        let shape = self.synth_shape_milli.map(|m| f32::from(m) / 1000.0);
        engine.synth_a.strip_shape = shape;
        engine.synth_b.strip_shape = shape;
        engine.synth_c.strip_shape = shape;
    }

    fn set_p_block(&self, engine: &mut Stage4Engine) {
        let table = self.synth_p.and_then(PSpec::table).map(|t| {
            if self.synth_noise_row_oracle {
                t.with(PWave::Noise, PBlock::from_milli(NOISE_ROW_ORACLE_MILLI))
            } else {
                t
            }
        });
        let p = self.synth_p.filter(|_| table.is_none()).map(PSpec::block);
        for s in [
            &mut engine.synth_a,
            &mut engine.synth_b,
            &mut engine.synth_c,
        ] {
            s.p_block = p;
            s.p_table = table;
        }
    }

    fn set_sample_kernel(&self, engine: &mut Stage4Engine) {
        engine.synth_a.sample_kernel_by_key = self.sample_kernel_key;
        engine.synth_b.sample_kernel_by_key = self.sample_kernel_key;
        engine.synth_c.sample_kernel_by_key = self.sample_kernel_key;
        engine.synth_a.sample_pitch_fw = self.sample_pitch_fw;
        engine.synth_b.sample_pitch_fw = self.sample_pitch_fw;
        engine.synth_c.sample_pitch_fw = self.sample_pitch_fw;
        for s in [
            &mut engine.synth_a,
            &mut engine.synth_b,
            &mut engine.synth_c,
        ] {
            s.sample_unison_fw = self.sample_unison_fw;
            s.sample_slots_fw = self.sample_slots_fw;
        }
        engine.synth_a.sample_deemphasis = self.sample_deemphasis;
        engine.synth_b.sample_deemphasis = self.sample_deemphasis;
        engine.synth_c.sample_deemphasis = self.sample_deemphasis;
        engine.synth_a.sample_map_gain = self.sample_map_gain;
        engine.synth_b.sample_map_gain = self.sample_map_gain;
        engine.synth_c.sample_map_gain = self.sample_map_gain;
        engine.synth_a.firmware_velocity = self.synth_velocity_fw;
        engine.synth_b.firmware_velocity = self.synth_velocity_fw;
        engine.synth_c.firmware_velocity = self.synth_velocity_fw;
    }

    fn set_stages(&self, engine: &mut Stage4Engine) {
        engine.synth_a.strip_stages = self.synth_stages;
        engine.synth_b.strip_stages = self.synth_stages;
        engine.synth_c.strip_stages = self.synth_stages;
        let law = self.synth_filter_law_milli.map(|m| f32::from(m) / 1000.0);
        engine.synth_a.fw_filter_law = law;
        engine.synth_b.fw_filter_law = law;
        engine.synth_c.fw_filter_law = law;
        let sup = self.synth_super_lp24_milli.map(|m| f32::from(m) / 1000.0);
        engine.synth_a.super_lp24_scale = sup;
        engine.synth_b.super_lp24_scale = sup;
        engine.synth_c.super_lp24_scale = sup;
        engine.synth_a.fw_resonance = self.synth_fw_resonance;
        engine.synth_b.fw_resonance = self.synth_fw_resonance;
        engine.synth_c.fw_resonance = self.synth_fw_resonance;
        engine.synth_a.fw_res_smooth = self.synth_res_smooth;
        engine.synth_b.fw_res_smooth = self.synth_res_smooth;
        engine.synth_c.fw_res_smooth = self.synth_res_smooth;
        let uni = self
            .synth_unison_gain_milli
            .map_or(1.0, |m| f32::from(m) / 1000.0);
        engine.synth_a.unison_gain = uni;
        engine.synth_a.unison_fw_weights = self.synth_unison_weights;
        engine.synth_b.unison_fw_weights = self.synth_unison_weights;
        engine.synth_c.unison_fw_weights = self.synth_unison_weights;
        engine.synth_a.filter_type_gain = self.synth_filter_gain;
        engine.synth_b.filter_type_gain = self.synth_filter_gain;
        engine.synth_c.filter_type_gain = self.synth_filter_gain;
        engine.synth_a.fw_env_law = self.synth_fw_env_law;
        engine.synth_b.fw_env_law = self.synth_fw_env_law;
        engine.synth_c.fw_env_law = self.synth_fw_env_law;
        engine.synth_a.fw_env_law_ladder = self.synth_fw_env_law_ladder;
        engine.synth_b.fw_env_law_ladder = self.synth_fw_env_law_ladder;
        engine.synth_c.fw_env_law_ladder = self.synth_fw_env_law_ladder;
        engine.synth_a.fw_lfo_law = self.synth_fw_lfo_law;
        engine.synth_b.fw_lfo_law = self.synth_fw_lfo_law;
        engine.synth_c.fw_lfo_law = self.synth_fw_lfo_law;
        engine.synth_a.fw_lfo_unipolar = self.synth_lfo_unipolar;
        engine.synth_a.fw_lfo_pitch_unipolar = self.synth_lfo_pitch_unipolar;
        engine.synth_a.fw_filter_drive = self.synth_filter_drive;
        engine.synth_b.fw_lfo_unipolar = self.synth_lfo_unipolar;
        engine.synth_b.fw_lfo_pitch_unipolar = self.synth_lfo_pitch_unipolar;
        engine.synth_b.fw_filter_drive = self.synth_filter_drive;
        engine.synth_c.fw_lfo_unipolar = self.synth_lfo_unipolar;
        engine.synth_c.fw_lfo_pitch_unipolar = self.synth_lfo_pitch_unipolar;
        engine.synth_a.set_fw_lfo_gen(self.synth_fw_lfo_gen);
        engine.synth_b.set_fw_lfo_gen(self.synth_fw_lfo_gen);
        engine.synth_c.set_fw_lfo_gen(self.synth_fw_lfo_gen);
        engine.synth_a.lfo_program_clock = self.synth_lfo_clock;
        engine.synth_b.lfo_program_clock = self.synth_lfo_clock;
        engine.synth_c.lfo_program_clock = self.synth_lfo_clock;
        engine.synth_c.fw_filter_drive = self.synth_filter_drive;
        engine.synth_a.fw_ladder_law = self.synth_ladder_law;
        engine.synth_b.fw_ladder_law = self.synth_ladder_law;
        engine.synth_c.fw_ladder_law = self.synth_ladder_law;
        engine.synth_a.fw_ladder_rate = self.synth_ladder_rate;
        engine.synth_b.fw_ladder_rate = self.synth_ladder_rate;
        engine.synth_c.fw_ladder_rate = self.synth_ladder_rate;
        engine.synth_a.fw_ladder_oversample = self.synth_ladder_oversample;
        engine.synth_b.fw_ladder_oversample = self.synth_ladder_oversample;
        engine.synth_c.fw_ladder_oversample = self.synth_ladder_oversample;
        engine.synth_a.fw_ladder_host_rate = !self.synth_legacy_ladder_step;
        engine.synth_b.fw_ladder_host_rate = !self.synth_legacy_ladder_step;
        engine.synth_c.fw_ladder_host_rate = !self.synth_legacy_ladder_step;
        engine.synth_a.fw_osc_pre_filter = self.synth_osc_pre_filter;
        engine.synth_b.fw_osc_pre_filter = self.synth_osc_pre_filter;
        engine.synth_c.fw_osc_pre_filter = self.synth_osc_pre_filter;
        engine.synth_a.fw_adr_law = self.synth_fw_adr_law;
        engine.synth_b.fw_adr_law = self.synth_fw_adr_law;
        engine.synth_c.fw_adr_law = self.synth_fw_adr_law;
        engine.synth_a.settled_rates = self.synth_settled_rates;
        engine.synth_b.settled_rates = self.synth_settled_rates;
        engine.synth_c.settled_rates = self.synth_settled_rates;
        engine.synth_osc_env_morph = self.synth_osc_env_morph;
        engine.synth_b.unison_gain = uni;
        engine.synth_c.unison_gain = uni;
        engine.synth_a.fw_pure_waves = self.synth_pure_waves;
        engine.synth_b.fw_pure_waves = self.synth_pure_waves;
        engine.synth_c.fw_pure_waves = self.synth_pure_waves;
        engine.synth_a.fw_stage3 = self.synth_stage3;
        engine.synth_b.fw_stage3 = self.synth_stage3;
        engine.synth_c.fw_stage3 = self.synth_stage3;
        engine.synth_a.knob_words = self.synth_knob_words;
        engine.synth_b.knob_words = self.synth_knob_words;
        engine.synth_c.knob_words = self.synth_knob_words;
        engine.synth_a.fw_cutoff = self.synth_fw_cutoff;
        engine.synth_b.fw_cutoff = self.synth_fw_cutoff;
        engine.synth_c.fw_cutoff = self.synth_fw_cutoff;
        engine.synth_a.fm_unison = self.synth_fm_unison;
        engine.synth_b.fm_unison = self.synth_fm_unison;
        engine.synth_c.fm_unison = self.synth_fm_unison;
        engine.synth_a.osc_ctrl_env_fw_velocity = self.synth_osc_ctrl_env_velocity;
        engine.synth_b.osc_ctrl_env_fw_velocity = self.synth_osc_ctrl_env_velocity;
        engine.synth_c.osc_ctrl_env_fw_velocity = self.synth_osc_ctrl_env_velocity;
        engine.synth_a.osc_ctrl_fixed = self.synth_fixed_osc_ctrl;
        engine.synth_b.osc_ctrl_fixed = self.synth_fixed_osc_ctrl;
        engine.synth_c.osc_ctrl_fixed = self.synth_fixed_osc_ctrl;
        engine.synth_a.fw_osc_ctrl = self.synth_fw_osc_ctrl;
        engine.synth_b.fw_osc_ctrl = self.synth_fw_osc_ctrl;
        engine.synth_c.fw_osc_ctrl = self.synth_fw_osc_ctrl;
        engine.synth_a.octave_fw_limit = self.synth_octave_limit;
        engine.synth_b.octave_fw_limit = self.synth_octave_limit;
        engine.synth_c.octave_fw_limit = self.synth_octave_limit;
        engine.organ_octave_limit = self.organ_octave_limit;
        engine.organ_a.firmware_pipe_velocity = self.pipe_velocity;
        engine.organ_b.firmware_pipe_velocity = self.pipe_velocity;
        engine.organ_a.firmware_b3_chain_swell = self.b3_chain_swell;
        engine.organ_b.firmware_b3_chain_swell = self.b3_chain_swell;
        engine.piano_octave_limit = self.piano_octave_limit;
        engine.synth_a.set_arp_range_law(self.synth_arp_range_law);
        engine.synth_b.set_arp_range_law(self.synth_arp_range_law);
        engine.synth_c.set_arp_range_law(self.synth_arp_range_law);
        engine.synth_a.set_arp_step_law(self.synth_arp_step_law);
        engine.synth_b.set_arp_step_law(self.synth_arp_step_law);
        engine.synth_c.set_arp_step_law(self.synth_arp_step_law);
        engine.synth_a.arp_late_key = self.synth_arp_late_key;
        engine.synth_b.arp_late_key = self.synth_arp_late_key;
        engine.synth_c.arp_late_key = self.synth_arp_late_key;
        engine.synth_a.arp_accent_law = self.synth_arp_accent_law;
        engine.synth_b.arp_accent_law = self.synth_arp_accent_law;
        engine.synth_c.arp_accent_law = self.synth_arp_accent_law;
        engine.synth_a.gate_pattern_start = self.synth_gate_pattern_start;
        engine.synth_b.gate_pattern_start = self.synth_gate_pattern_start;
        engine.synth_c.gate_pattern_start = self.synth_gate_pattern_start;
        engine.synth_a.glide_law = self.synth_glide_law;
        engine.synth_b.glide_law = self.synth_glide_law;
        engine.synth_c.glide_law = self.synth_glide_law;
        engine.synth_a.set_fw_voice_pool(self.synth_fw_voice_pool);
        engine.synth_b.set_fw_voice_pool(self.synth_fw_voice_pool);
        engine.synth_c.set_fw_voice_pool(self.synth_fw_voice_pool);
        engine.synth_a.sample_silence = self.synth_sample_silence;
        engine.synth_b.sample_silence = self.synth_sample_silence;
        engine.synth_c.sample_silence = self.synth_sample_silence;
        engine.synth_a.mono_return_law = self.synth_mono_return_law;
        engine.synth_b.mono_return_law = self.synth_mono_return_law;
        engine.synth_c.mono_return_law = self.synth_mono_return_law;
        engine.synth_a.mono_hold_window = self.synth_mono_hold_window;
        engine.synth_b.mono_hold_window = self.synth_mono_hold_window;
        engine.synth_c.mono_hold_window = self.synth_mono_hold_window;
        engine.synth_a.mono_restart = self.synth_mono_restart;
        engine.synth_b.mono_restart = self.synth_mono_restart;
        engine.synth_c.mono_restart = self.synth_mono_restart;
        engine.synth_a.sample_zone_fw = self.sample_zone_fw;
        engine.synth_b.sample_zone_fw = self.sample_zone_fw;
        engine.synth_c.sample_zone_fw = self.sample_zone_fw;
        engine.synth_a.cut_on_sound_change = !self.seamless_sound_change;
        engine.synth_b.cut_on_sound_change = !self.seamless_sound_change;
        engine.synth_c.cut_on_sound_change = !self.seamless_sound_change;
        engine.piano_a.cut_on_sound_change = !self.seamless_sound_change;
        engine.piano_b.cut_on_sound_change = !self.seamless_sound_change;
        engine.synth_a.fw_vibrato_law = self.synth_vibrato_law;
        engine.synth_b.fw_vibrato_law = self.synth_vibrato_law;
        engine.synth_c.fw_vibrato_law = self.synth_vibrato_law;
        engine.synth_a.stage_unison = self.synth_stage_unison;
        engine.synth_b.stage_unison = self.synth_stage_unison;
        engine.synth_c.stage_unison = self.synth_stage_unison;
        engine.synth_a.unison_sync = self.synth_unison_sync;
        engine.synth_a.fw_drive_filter_off = self.synth_drive_filter_off;
        engine.synth_a.fw_filter_2f = self.synth_filter_2f;
        engine.synth_b.unison_sync = self.synth_unison_sync;
        engine.synth_b.fw_drive_filter_off = self.synth_drive_filter_off;
        engine.synth_b.fw_filter_2f = self.synth_filter_2f;
        engine.synth_c.unison_sync = self.synth_unison_sync;
        engine.synth_c.fw_drive_filter_off = self.synth_drive_filter_off;
        engine.synth_c.fw_filter_2f = self.synth_filter_2f;
        engine.synth_a.fw_osc_stage_rate = self.synth_osc_stage_rate;
        engine.synth_b.fw_osc_stage_rate = self.synth_osc_stage_rate;
        engine.synth_c.fw_osc_stage_rate = self.synth_osc_stage_rate;
        engine.synth_a.layer_pan_law = self.synth_layer_pan;
        engine.synth_a.voice_channels = self.synth_voice_channels;
        engine.synth_b.layer_pan_law = self.synth_layer_pan;
        engine.synth_b.voice_channels = self.synth_voice_channels;
        engine.synth_c.layer_pan_law = self.synth_layer_pan;
        engine.synth_c.voice_channels = self.synth_voice_channels;
        engine.synth_a.fw_shape_waves = self.synth_fw_shape;
        engine.synth_b.fw_shape_waves = self.synth_fw_shape;
        engine.synth_c.fw_shape_waves = self.synth_fw_shape;
        engine.synth_a.osc_env_linear_attack = self.synth_osc_env_linear_attack;
        engine.synth_b.osc_env_linear_attack = self.synth_osc_env_linear_attack;
        engine.synth_c.osc_env_linear_attack = self.synth_osc_env_linear_attack;
        engine.synth_a.fw_rare_waves = self.synth_fw_rare_waves;
        engine.synth_b.fw_rare_waves = self.synth_fw_rare_waves;
        engine.synth_c.fw_rare_waves = self.synth_fw_rare_waves;
        engine.synth_a.knob_laws = self.synth_knob_laws;
        engine.synth_b.knob_laws = self.synth_knob_laws;
        engine.synth_c.knob_laws = self.synth_knob_laws;
        engine.synth_a.wave_bank = self.synth_wave_bank;
        engine.synth_b.wave_bank = self.synth_wave_bank;
        engine.synth_c.wave_bank = self.synth_wave_bank;
        if self.synth_wave_bank {
            crate::synth::prepare_wave_bank(); // parse the tables outside the audio thread
        }
        // Toggling this, like the other opt-in render-path flags above, takes effect on the very
        // next sample of every voice, sounding or not: `render.rs` builds a voice's firmware
        // stream lazily and resets it if the program's strip type changed since. The FM and
        // P-word caches `FmProgram::select` needs are warmed unconditionally by
        // `Stage4Engine::new`, not here: `apply_decoded_layer` builds `fw_fm_program` for every
        // `Fm`-mode layer regardless of this flag (so a flag flip mid-note has the program ready,
        // D305), so gating the warm-up on `synth_fw_fm` would miss the flag-off case that still
        // reaches `FmProgram::select` on the very first `Fm` program load (CodeRabbit, PR #866).
        engine.synth_a.fw_fm_voice = self.synth_fw_fm;
        engine.synth_b.fw_fm_voice = self.synth_fw_fm;
        engine.synth_c.fw_fm_voice = self.synth_fw_fm;
        engine.synth_a.fm_note_phases = self.synth_fm_phases;
        engine.synth_b.fm_note_phases = self.synth_fm_phases;
        engine.synth_c.fm_note_phases = self.synth_fm_phases;
    }

    fn set_measured_laws(&self, engine: &mut Stage4Engine) {
        engine.synth_a.measured_laws = self.measured_laws;
        engine.synth_b.measured_laws = self.measured_laws;
        engine.synth_c.measured_laws = self.measured_laws;
    }

    /// Short human-readable summary of the active paths (`"defaults"` when none is on).
    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.legacy_organ_sustain_pedal {
            parts.push("legacy-organ-sustain-pedal".into());
        }
        if let Some(t) = self.tone_source {
            parts.push(format!("tone={t:?}"));
        }
        if let Some(f) = self.filter_engine {
            parts.push(format!("filter={f:?}"));
        }
        if self.synth_chain != Self::default().synth_chain {
            parts.push(format!("chain={:?}", self.synth_chain));
        }
        if let Some(b) = self.organ_key_click {
            parts.push(format!("organ-key-click={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.vox_key_queue {
            parts.push(format!("vox-key-queue={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.leslie_program_fields {
            let v = if b { "on" } else { "off" };
            parts.push(format!("leslie-program-fields={v}"));
        }
        if self.vox_vibrato_program == Some(false) {
            parts.push("vox-vibrato-program=off".into());
        }
        if let Some(b) = self.b3_wheel_law {
            parts.push(format!("b3-wheel-law={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.b3_key_weights {
            parts.push(format!("b3-key-weights={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.pipe_steps {
            parts.push(format!("pipe-steps={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.b3_percussion_weights {
            parts.push(format!(
                "b3-percussion-weights={}",
                if b { "on" } else { "off" }
            ));
        }
        if let Some(b) = self.b3_tail {
            parts.push(format!("b3-tail={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.farfisa_processor {
            let fallback = b && !matches!(crate::organ::farfisa_firmware_status(), Ok(true));
            parts.push(format!(
                "farfisa-processor={}{}",
                if b { "on" } else { "off" },
                if fallback {
                    " (no OS update file: non-firmware Farfisa model)"
                } else {
                    ""
                }
            ));
        }
        if self.b3_percussion_gain == Some(false) {
            parts.push("b3-percussion-gain=off".into());
        }
        if self.b3_percussion_envelope == Some(false) {
            parts.push("b3-percussion-envelope=off".into());
        }
        if let Some(b) = self.b3_bass_processor {
            let fallback = b && !matches!(crate::organ::b3_bass_firmware_status(), Ok(true));
            parts.push(format!(
                "b3-bass-processor={}{}",
                if b { "on" } else { "off" },
                if fallback {
                    " (no OS update file: stage off)"
                } else {
                    ""
                }
            ));
        }
        if let Some(b) = self.b3_bass_leak {
            parts.push(format!("b3-bass-leak={}", if b { "on" } else { "off" }));
        }
        if self.percussion_b3_only == Some(false) {
            parts.push("percussion-b3-only=off".into());
        }
        if let Some(b) = self.pipe2_wave {
            parts.push(format!("pipe2-wave={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.b3_scanner {
            parts.push(format!("b3-scanner={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.b3_scanner_only {
            parts.push(format!("b3-scanner-only={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.b3_voice_alloc {
            parts.push(format!("b3-voice-alloc={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.farfisa_vibrato {
            parts.push(format!("farfisa-vibrato={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.pipe_vibrato {
            parts.push(format!("pipe-vibrato={}", if b { "on" } else { "off" }));
        }
        if let Some(b) = self.b3_processor_fast {
            parts.push(format!(
                "b3-processor-fast={}",
                if b { "on" } else { "off" }
            ));
        }
        if let Some(b) = self.b3_processor {
            let fallback = b && !matches!(crate::organ::b3_bass_firmware_status(), Ok(true));
            parts.push(format!(
                "b3-processor={}{}",
                if b { "on" } else { "off" },
                if fallback {
                    " (no OS update file: stage off)"
                } else {
                    ""
                }
            ));
        }
        let ports = self.fx.ports_on();
        let all_ports = crate::fx::FX_PORT_NAMES.len();
        if ports.len() == all_ports {
            // every port is the default since D410, so "fx" names an option only when it is not
            if FirmwareFx::DEFAULT.ports_on().len() != all_ports {
                parts.push("fx".into());
            }
        } else {
            // Ports that are on by default (`mod2`, D163) are not an option; their absence is.
            parts.extend(
                ports
                    .iter()
                    .filter(|p| !FirmwareFx::DEFAULT.port(p))
                    .map(|p| (*p).to_string()),
            );
            let off: Vec<&str> = crate::fx::FX_PORT_NAMES
                .into_iter()
                .filter(|p| FirmwareFx::DEFAULT.port(p) && !self.fx.port(p))
                .collect();
            if !off.is_empty() {
                // `legacy-reverb` when only the D410 reverb ports are off, `legacy-fx-ports` when
                // only the D173 ports (and maybe those) are off, else `legacy-mod2` as before.
                let pre = FirmwareFx::PRE_PARITY;
                let only_reverb = off.iter().all(|p| p.starts_with("reverb"));
                let only_d171 = off.iter().all(|p| !pre.port(p));
                parts.push(
                    if only_reverb {
                        "legacy-reverb"
                    } else if only_d171 {
                        "legacy-fx-ports"
                    } else {
                        "legacy-mod2"
                    }
                    .into(),
                );
            }
        }
        if !self.piano_firmware_level {
            parts.push("legacy-piano".into());
        }
        if self.piano_dyn_comp {
            parts.push("piano-dyn-comp".into());
        }
        if self.piano_extra_mute {
            parts.push("piano-extra-mute".into());
        }
        if self.piano_soft_release {
            parts.push("piano-soft-release".into());
        }
        if self.piano_string_res_gate {
            parts.push("piano-string-res-gate".into());
        }
        if self.piano_release_time {
            parts.push("piano-release-time".into());
        }
        if self.piano_key_up_rate {
            parts.push("piano-keyup-rate".into());
        }
        if self.piano_half_pedal {
            parts.push("piano-half-pedal".into());
        }
        if self.piano_deemphasis {
            parts.push("piano-deemphasis".into());
        }
        if self.piano_shaped_release {
            let loaded = matches!(
                crate::piano::shaped_release::shaped_release_status(),
                Ok(true)
            );
            parts.push(if loaded {
                "piano-shaped-release".into()
            } else {
                "piano-shaped-release (no OS file: engine release)".into()
            });
        }
        if self.piano_resonance_voices {
            let loaded = matches!(
                crate::piano::resonance_voices::resonance_voices_status(),
                Ok(true)
            );
            parts.push(if loaded {
                "piano-resonance-voices".into()
            } else {
                "piano-resonance-voices (no OS file: engine resonators)".into()
            });
        }
        if self.velocity_curves {
            let loaded = matches!(
                crate::engine::fw_velocity_curves::velocity_curves_status(),
                Ok(true)
            );
            parts.push(if loaded {
                "velocity-curves".into()
            } else {
                "velocity-curves (no OS file: engine curves)".into()
            });
        }
        if self.master_stage {
            parts.push("master-stage".into());
        }
        if !self.leslie_rotor_period {
            parts.push("legacy-leslie-rotor-period".into());
        }
        if self.appendix_cc {
            parts.push("firmware-appendix-cc".into());
        }
        if self.b3_weight_step {
            parts.push("b3-weight-step".into());
        }
        if let Some(b) = self.pipe_key_click {
            parts.push(format!("pipe-key-click={}", if b { "on" } else { "off" }));
        }
        if self.piano_fx1_front {
            parts.push("piano-fx1-front".into());
        }
        if self.organ_drawbar_morph {
            parts.push("organ-drawbar-morph".into());
        }
        if !self.output_limiter {
            parts.push("legacy-output-limiter".into());
        }
        if !self.tap_tempo {
            parts.push("legacy-tap-tempo".into());
        }
        if !self.pedal_gain_law {
            parts.push("legacy-pedal-gain".into());
        }
        if !self.master_volume_smooth {
            parts.push("legacy-master-volume-step".into());
        }
        if !self.midi_cc {
            parts.push("legacy-midi-cc".into());
        }
        if self.master_compressor {
            parts.push("master-compressor".into());
        }
        if self.measured_laws {
            parts.push("measured".into());
        }
        if !self.firmware_routing {
            parts.push("legacy-routing".into());
        }
        if self.piano_bus_scale {
            parts.push("piano-bus".into());
        }
        if !self.piano_touch {
            parts.push("legacy-piano-touch".into());
        }
        if !self.synth_velocity_fw {
            parts.push("legacy-synth-velocity".into());
        }
        if self.piano_slew {
            parts.push("piano-slew".into());
        }
        if self.piano_unison {
            parts.push("piano-unison".into());
        }
        for (on, name) in [
            (self.sustain_hold, "sustain-hold"),
            (self.synth_restrike, "synth-restrike"),
            (self.pedal_follows_panel, "pedal-follows-panel"),
            (self.extern_octave, "extern-octave-shift"),
        ] {
            if on {
                parts.push(name.into());
            }
        }
        if self.piano_type_gating {
            parts.push("piano-type-gating".into());
        }
        if !self.piano_pedal_voices {
            parts.push("legacy-piano-pedal-voices".into());
        }
        if !self.pedal_cc64 {
            parts.push("legacy-pedal-cc64".into());
        }
        for (on, name) in [
            (self.control_laws.swell, "swell-law"),
            (!self.control_laws.volume, "legacy-volume-law"),
            (self.control_laws.bend, "bend-law"),
        ] {
            if on {
                parts.push(name.into());
            }
        }
        if !self.piano_soft_pedal {
            parts.push("legacy-piano-soft-pedal".into());
        }
        if !self.piano_pedal_restrike {
            parts.push("legacy-piano-pedal-restrike".into());
        }
        if self.legacy_vox {
            parts.push("legacy-vox".into());
        }
        if self.legacy_b3 {
            parts.push("legacy-b3".into());
        }
        if self.piano_string_res {
            parts.push("piano-string-res".into());
        }
        if self.salamander_pedal_noise {
            parts.push("salamander-pedal-noise".into());
        }
        if self.classic_pedal_noise {
            parts.push("classic-pedal-noise".into());
        }
        if self.piano_timbre_gain {
            parts.push("piano-timbre".into());
        }
        if self.piano_chain_scale {
            parts.push("piano-chain".into());
        }
        if self.piano_smp_ring {
            parts.push("piano-smp-ring".into());
        }
        if !self.sample_loop_fw {
            parts.push("legacy-sample-loop".into());
        }
        if let Some(on) = self.sample_voice_eq {
            parts.push(format!("sample-voice-eq={}", if on { "on" } else { "off" }));
        }
        if let Some(on) = self.sample_vel_filter {
            parts.push(format!(
                "sample-vel-filter={}",
                if on { "on" } else { "off" }
            ));
        }
        if self.sample_string_release {
            parts.push("sample-string-release".into());
        }
        if !self.piano_layer_law {
            parts.push("legacy-piano-layer-law".into());
        }
        if self.fx_defaults {
            parts.push("fx-defaults".into());
        }
        if self.fx_defaults_reset {
            parts.push("fx-defaults-reset".into());
        }
        if self.fx_defaults_reset7 {
            parts.push("fx-defaults-reset7".into());
        }
        if !self.fx_rate_match {
            parts.push("legacy-fx-rate".into());
        }
        if self.fx_idle_skip {
            parts.push("fx-idle-skip".into());
        }
        if !self.synth_layer_law {
            parts.push("legacy-synth-layer".into());
        }
        if !self.measured_tick {
            parts.push("legacy-1khz-tick".into());
        }
        if self.zone_transposed_key {
            parts.push("zone-transposed-key".into());
        }
        if self.program_fx_global {
            parts.push("program-fx-global".into());
        }
        if !self.firmware_morph {
            parts.push("legacy-morph".into());
        }
        if !self.arp_firmware {
            parts.push("legacy-arp".into());
        }
        if self.arp_firmware && !self.arp_firmware_gate {
            parts.push("no-arp-gate".into());
        }
        if let Some(m) = self.synth_shape_milli {
            parts.push(format!("shape={:.2}", f32::from(m) / 1000.0));
        }
        if self.synth_p != Self::default().synth_p {
            parts.push(format!("synth-p={:?}", self.synth_p));
        }
        if !self.synth_stages {
            parts.push("no-stages".into());
        }
        if !self.synth_fw_resonance {
            parts.push("legacy-resonance".into());
        }
        if !self.synth_res_smooth {
            parts.push("legacy-res-smooth".into());
        }
        if !self.synth_pure_waves {
            parts.push("legacy-pure-waves".into());
        }
        if self.synth_fm_unison {
            parts.push("fm-unison".into());
        }
        if self.synth_octave_limit {
            parts.push("octave-limit".into());
        }
        if !self.synth_arp_step_law && self.arp_firmware {
            parts.push("legacy-synth-arp-step-law".into());
        }
        if !self.synth_arp_late_key && self.synth_arp_step_law {
            parts.push("legacy-synth-arp-late-key".into());
        }
        if self.synth_stage_unison {
            parts.push("stage-unison".into());
        }
        if self.synth_osc_stage_rate {
            parts.push("osc-stage-rate".into());
        }
        if self.synth_unison_sync {
            parts.push("unison-sync".into());
        }
        if self.synth_drive_filter_off {
            parts.push("drive-filter-off".into());
        }
        if self.synth_filter_2f {
            parts.push("filter-2f".into());
        }
        if self.synth_voice_channels {
            parts.push("synth-voice-channels".into());
        }
        if self.sample_map_gain {
            parts.push("sample-map-gain".into());
        }
        if !self.synth_layer_pan {
            parts.push("legacy-synth-layer-pan".into());
        }
        if self.legacy_synth_stage_unison {
            parts.push("legacy-synth-stage-unison".into());
        }
        if self.synth_fw_shape {
            parts.push("fw-shape".into());
        }
        if self.synth_osc_env_linear_attack {
            parts.push("osc-env-linear-attack".into());
        }
        if self.synth_fw_rare_waves {
            parts.push("fw-rare-waves".into());
        }
        if self.synth_filter_gain {
            parts.push("filter-gain".into());
        }
        if self.synth_fw_env_law {
            parts.push("fw-env-law".into());
        }
        if !self.synth_fw_env_law_ladder {
            parts.push("legacy-fw-env-law-ladder".into());
        }
        if self.synth_lfo_clock {
            parts.push("synth-lfo-clock".into());
        }
        if !self.synth_fw_lfo_law {
            parts.push("legacy-lfo-law".into());
        }
        if !self.synth_ladder_law {
            parts.push("no-ladder-law".into());
        }
        if !self.synth_ladder_rate {
            parts.push("legacy-ladder-rate".into());
        }
        if self.synth_ladder_oversample {
            parts.push("ladder-oversample".into());
        }
        if self.synth_legacy_ladder_step {
            parts.push("legacy-ladder-step".into());
        }
        if !self.synth_osc_pre_filter {
            parts.push("legacy-osc-pre-filter".into());
        }
        if self.synth_fw_adr_law {
            parts.push("fw-adr-law".into());
        }
        if self.synth_noise_row_oracle {
            parts.push("noise-row-oracle".into());
        }
        if !self.synth_osc_env_morph {
            parts.push("legacy-osc-env-morph".into());
        }
        if let Some(m) = self.synth_unison_gain_milli {
            parts.push(format!("synth-unison-gain={:.3}", f32::from(m) / 1000.0));
        }
        if let Some(m) = self.synth_filter_law_milli {
            parts.push(format!("synth-filter-law={:.3}", f32::from(m) / 1000.0));
        }
        if let Some(m) = self.synth_super_lp24_milli {
            parts.push(format!("synth-super-lp24={:.3}", f32::from(m) / 1000.0));
        }
        if !self.synth_knob_laws {
            parts.push("no-knob-laws".into());
        }
        if self.synth_wave_bank {
            parts.push("wave-bank".into());
        }
        if self.synth_fm_phases {
            parts.push("fm-phases".into());
        }
        if self.rotary_cabinet {
            parts.push("rotary-cabinet=on".into());
        }
        if self.leslie_firmware {
            parts.push(format!(
                "leslie=firmware ring={} gain={:+.1}dB drive={}",
                leslie_ring_name(self.leslie_ring),
                self.leslie_gain_mdb as f32 / 1000.0,
                if self.leslie_drive { "program" } else { "boot" }
            ));
        }
        if self.leslie_bus {
            parts.push(format!(
                "leslie-bus=firmware ring={} gain={:+.1}dB drive={}",
                leslie_ring_name(self.leslie_ring),
                self.leslie_gain_mdb as f32 / 1000.0,
                if self.leslie_drive { "program" } else { "boot" }
            ));
        }
        if !self.sample_kernel_key {
            parts.push("sample-kernel=ratio".into());
        }
        if !self.sample_pitch_fw {
            parts.push("sample-pitch=equal".into());
        }
        if self.sample_unison_fw {
            parts.push("sample-unison-fw".into());
        }
        if self.sample_slots_fw {
            parts.push("sample-octave-slots-fw".into());
        }
        if self.legacy_pump {
            parts.push("legacy-pump".into());
        }
        if !self.fx.compressor_row && self.fx.compressor && FirmwareFx::DEFAULT.compressor_row {
            parts.push("legacy-compressor-row".into());
        }
        if !self.fx.lp24
            && FirmwareFx::DEFAULT.lp24
            && !parts
                .iter()
                .any(|p| p == "legacy-fx-ports" || p == "legacy-mod2")
        {
            parts.push("legacy-lp24".into());
        }
        if self.fx.mod1_unit_calls {
            parts.push("mod1-unit-calls".into());
        }
        if self.fx.compressor_first {
            parts.push("fx-compressor-first".into());
        }
        if !self.fx.mod_fx_laws
            && FirmwareFx::DEFAULT.mod_fx_laws
            && !parts
                .iter()
                .any(|p| p == "legacy-fx-ports" || p == "legacy-mod2")
        {
            parts.push("legacy-mod-fx-laws".into());
        }
        if !self.fx.clean_drive
            && FirmwareFx::DEFAULT.clean_drive
            && !parts
                .iter()
                .any(|p| p == "legacy-fx-ports" || p == "legacy-mod2")
        {
            parts.push("legacy-clean-drive".into());
        }
        if !self.fx.pump_ped
            && FirmwareFx::DEFAULT.pump_ped
            && !parts
                .iter()
                .any(|p| p == "legacy-fx-ports" || p == "legacy-mod2")
        {
            parts.push("legacy-pump-pedal".into());
        }
        if self.fx.pump_clock_kbd_restart {
            parts.push("pump-clock-kbd-restart".into());
        }
        for (on, name) in [
            (self.fx.delay_line, "fx-delay-line"),
            (self.fx.delay_fb_type_words, "fx-delay-fb-type-words"),
            (self.fx.delay_bus_scale, "fx-delay-bus-scale"),
            (self.fx.wah_ped_rest, "fx-wah-ped-rest"),
            (self.fx.delay_time_fade, "fx-delay-time-fade"),
            (self.fx.synth_cab, "fx-synth-cab"),
            (self.fx.delay_analog_fw, "fx-delay-analog"),
            (self.fx.to_rotary_no_drive, "fx-to-rotary-bypass"),
            (self.fx.eq_synth_words, "eq-synth-words"),
            (self.fx.reverb_sharc_bounds, "fx-reverb-sharc-bounds"),
        ] {
            if on {
                parts.push(name.into());
            }
        }
        crate::render_opts_fx_flips::summarize(&self.fx, &mut parts);
        crate::render_opts_flips::summarize(self, &mut parts);
        crate::render_opts_ported::summarize(self, &mut parts);
        crate::render_opts_reverb::summarize(&self.fx, &mut parts);
        crate::render_opts_verified::summarize(self, &mut parts);
        crate::render_opts_batch2::summarize(self, &mut parts);
        crate::render_opts_level::summarize(self, &mut parts);
        if !self.fx.chorus_ext40
            && FirmwareFx::DEFAULT.chorus_ext40
            && !parts
                .iter()
                .any(|p| p == "legacy-fx-ports" || p == "legacy-mod2")
        {
            parts.push("legacy-chorus-ext40".into());
        }
        if let Some(a) = self.amp_path {
            parts.push(format!("amp={}", if a { "firmware" } else { "engine" }));
        }
        if self.rotary_drive != RotaryDrive::Engine {
            parts.push(format!("rotary={:?}", self.rotary_drive));
        }
        if parts.is_empty() {
            "defaults".into()
        } else {
            parts.join(" ")
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn firmware_morph_is_the_default_and_legacy_morph_opts_out() {
        let o = FirmwareOptions::from_args(&args(&[])).unwrap();
        assert!(o.firmware_morph && !o.summary().contains("legacy-morph"));
        assert!(FirmwareOptions::firmware_all().firmware_morph);
        assert!(!FirmwareOptions::legacy_all().firmware_morph);
        let off = FirmwareOptions::from_args(&args(&["--legacy-morph"])).unwrap();
        assert!(!off.firmware_morph && off.summary().contains("legacy-morph"));
        // the older spelling stays accepted
        let on = FirmwareOptions::from_args(&args(&["--firmware-morph"])).unwrap();
        assert!(on.firmware_morph);
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.firmware_morph, "the engine default is the firmware law");
        off.apply_to(&mut e);
        assert!(!e.firmware_morph);
        on.apply_to(&mut e);
        assert!(e.firmware_morph);
    }

    #[test]
    fn zone_transposed_key_is_opt_in() {
        let o = FirmwareOptions::default();
        assert!(!o.zone_transposed_key && !o.summary().contains("zone-transposed-key"));
        let on = FirmwareOptions::from_args(&args(&["--zone-transposed-key"])).unwrap();
        assert!(on.zone_transposed_key && on.summary().contains("zone-transposed-key"));
    }

    #[test]
    fn synth_sustain_pedal_is_on_by_default_and_only_touches_the_synth_layers() {
        let synth_off = [false, false, true, true, false, false, false];
        let synth_on = [false, false, true, true, true, true, true];
        let o = FirmwareOptions::default();
        assert!(o.synth_sustain_pedal && o.summary() == "defaults");
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.synth_sustain_program);
        assert_eq!(e.pedals.sustped, synth_on);
        let off = FirmwareOptions::from_args(&args(&["--legacy-synth-sustain-pedal"])).unwrap();
        assert!(off.summary().contains("legacy-synth-sustain-pedal"));
        off.apply_to(&mut e);
        assert_eq!(e.pedals.sustped, synth_off);
        assert!(!FirmwareOptions::legacy_all().synth_sustain_pedal);
        // the old opt-in spelling stays accepted
        let on = FirmwareOptions::from_args(&args(&["--synth-sustain-pedal"])).unwrap();
        assert!(on.synth_sustain_pedal);
        // a loaded program's own SUSTPED bits win over the blanket default
        let mut prog = crate::cbin::ProgramDecoded::default();
        prog.global.synth_sustain = [true, false, true];
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&prog);
        o.apply_to(&mut e);
        assert_eq!(e.pedals.sustped[4..7], [true, false, true]);
        off.apply_to(&mut e);
        assert_eq!(e.pedals.sustped[4..7], [false; 3]);
    }

    #[test]
    fn rotary_drive_scaled_maps_the_preset_unit_to_the_engine_unit() {
        let mut e = Stage4Engine::new(48_000.0);
        e.organ_a.rotary_drive = 2.44;
        e.organ_b.rotary_drive = 12.0;
        apply_rotary_scaled(&mut e);
        assert!((e.organ_a.rotary_drive - 0.244).abs() < 1e-6);
        assert_eq!(e.organ_b.rotary_drive, 1.0, "clamped to the engine range");
    }

    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn from_args_no_env(a: &[String]) -> Result<FirmwareOptions, String> {
        FirmwareOptions::from_args_with_env(a, None)
    }

    #[test]
    fn the_filter_2f_flag_is_opt_in_and_reaches_the_three_synth_layers() {
        assert!(!from_args_no_env(&[]).unwrap().synth_filter_2f);
        assert!(!FirmwareOptions::firmware_all().synth_filter_2f);
        let o = from_args_no_env(&args(&["--synth-filter-2f"])).unwrap();
        assert!(o.summary().contains("filter-2f"));
        let mut e = crate::engine::Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        for s in [&e.synth_a, &e.synth_b, &e.synth_c] {
            assert!(s.fw_filter_2f);
        }
    }

    #[test]
    fn the_drive_filter_off_flag_is_opt_in_and_reaches_the_three_synth_layers() {
        assert!(!from_args_no_env(&[]).unwrap().synth_drive_filter_off);
        let all = from_args_no_env(&args(&["--firmware-all"])).unwrap();
        assert!(!all.synth_drive_filter_off);
        let o = from_args_no_env(&args(&["--synth-drive-filter-off"])).unwrap();
        assert!(o.summary().contains("drive-filter-off"));
        let mut e = crate::engine::Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        for s in [&e.synth_a, &e.synth_b, &e.synth_c] {
            assert!(s.fw_drive_filter_off);
        }
    }

    #[test]
    fn the_osc_stage_rate_is_opt_in_and_reaches_every_layer() {
        assert!(!FirmwareOptions::default().synth_osc_stage_rate);
        assert!(!FirmwareOptions::firmware_all().synth_osc_stage_rate);
        let o = from_args_no_env(&args(&["--synth-osc-stage-rate"])).unwrap();
        assert!(o.synth_osc_stage_rate && o.summary().contains("osc-stage-rate"));
        let mut e = crate::engine::Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        for l in [&e.synth_a, &e.synth_b, &e.synth_c] {
            assert!(l.fw_osc_stage_rate);
        }
    }

    #[test]
    fn the_voice_channels_flag_reaches_the_three_synth_layers() {
        assert!(!from_args_no_env(&[]).unwrap().synth_voice_channels);
        let o = from_args_no_env(&args(&["--synth-voice-channels"])).unwrap();
        assert!(o.synth_voice_channels && o.summary().contains("synth-voice-channels"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.synth_a.voice_channels && e.synth_b.voice_channels && e.synth_c.voice_channels);
    }

    #[test]
    fn the_unison_sync_flag_reaches_the_three_synth_layers() {
        assert!(!from_args_no_env(&[]).unwrap().synth_unison_sync);
        let o = from_args_no_env(&args(&["--synth-unison-sync"])).unwrap();
        assert!(o.synth_unison_sync);
        assert!(o.summary().contains("unison-sync"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.synth_a.unison_sync && e.synth_b.unison_sync && e.synth_c.unison_sync);
    }

    #[test]
    fn the_layer_pan_is_on_by_default_and_has_a_legacy_opt_out() {
        assert!(from_args_no_env(&[]).unwrap().synth_layer_pan);
        assert!(FirmwareOptions::firmware_all().synth_layer_pan);
        assert!(!FirmwareOptions::legacy_all().synth_layer_pan);
        let e = Stage4Engine::new(48_000.0);
        assert!(e.synth_a.layer_pan_law && e.synth_b.layer_pan_law && e.synth_c.layer_pan_law);
        let o = from_args_no_env(&args(&["--legacy-synth-layer-pan"])).unwrap();
        assert!(!o.synth_layer_pan && o.summary().contains("legacy-synth-layer-pan"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(!e.synth_a.layer_pan_law && !e.synth_b.layer_pan_law && !e.synth_c.layer_pan_law);
    }

    #[test]
    fn the_wave_tables_value_reaches_only_the_wave_bank_default() {
        assert_eq!(from_args_no_env(&[]), Ok(FirmwareOptions::default()));
        let missing = Some("no-such-os-update-file");
        assert!(FirmwareOptions::from_args_with_env(&[], missing).is_err());
        let off = args(&["--no-synth-wave-bank"]);
        assert_eq!(
            FirmwareOptions::from_args_with_env(&off, missing),
            Ok(FirmwareOptions::default())
        );
    }

    #[test]
    fn from_args_parses_flags_presets_and_ignores_unknown() {
        assert_eq!(
            from_args_no_env(&args(&["gui", "--program", "x.ns4p"])),
            Ok(FirmwareOptions::default())
        );
        let o = from_args_no_env(&args(&[
            "--tone-source",
            "b3wheels",
            "--filter-engine",
            "firmware",
            "--synth-chain",
            "strip",
            "--b3-tail",
            "off",
            "--firmware-fx",
            "--firmware-piano-level",
            "--measured-laws",
        ]))
        .unwrap();
        assert_eq!(o.tone_source, Some(ToneWheelSource::B3Wheels));
        assert_eq!(o.b3_tail, Some(false));
        assert!(o.fx == FirmwareFx::ALL && o.piano_firmware_level && o.measured_laws);
        assert!(!o.piano_bus_scale, "the bus scale is opt-in");
        let bus = from_args_no_env(&args(&["--firmware-piano-bus"])).unwrap();
        assert!(bus.piano_bus_scale);
        assert!(
            o.piano_touch,
            "the program Touch curves are the default since D165"
        );
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.piano_a.firmware_touch && e.piano_b.firmware_touch);
        assert!(
            o.piano_pedal_voices && !o.summary().contains("legacy-piano-pedal-voices"),
            "the pedal-down firmware voices are the default since D262 (issue #679)"
        );
        assert!(e.piano_a.firmware_pedal_voices && e.piano_b.firmware_pedal_voices);
        assert!(FirmwareOptions::firmware_all().piano_pedal_voices);
        assert!(!FirmwareOptions::legacy_all().piano_pedal_voices);
        let legacy = from_args_no_env(&args(&["--legacy-piano-pedal-voices"])).unwrap();
        assert!(
            !legacy.piano_pedal_voices && legacy.summary().contains("legacy-piano-pedal-voices")
        );
        let mut e = Stage4Engine::new(48_000.0);
        legacy.apply_to(&mut e);
        assert!(!e.piano_a.firmware_pedal_voices && !e.piano_b.firmware_pedal_voices);
        let wins = from_args_no_env(&args(&[
            "--firmware-piano-pedal-voices",
            "--legacy-piano-pedal-voices",
        ]))
        .unwrap();
        assert!(!wins.piano_pedal_voices, "the legacy flag wins");
        // D279 (owner approved): the pedal laws of the firmware are the defaults
        assert!(o.pedal_cc64 && o.piano_soft_pedal && !o.summary().contains("legacy-pedal"));
        let mut e1 = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e1);
        assert!(e1.firmware_cc64 && e1.piano_a.firmware_soft_pedal);
        assert!(FirmwareOptions::firmware_all().pedal_cc64);
        assert!(!FirmwareOptions::legacy_all().pedal_cc64);
        assert!(!FirmwareOptions::legacy_all().piano_soft_pedal);
        let l =
            from_args_no_env(&args(&["--legacy-pedal-cc64", "--legacy-piano-soft-pedal"])).unwrap();
        assert!(!l.pedal_cc64 && !l.piano_soft_pedal);
        assert!(l.summary().contains("legacy-pedal-cc64"));
        assert!(l.summary().contains("legacy-piano-soft-pedal"));
        let mut e2 = Stage4Engine::new(48_000.0);
        l.apply_to(&mut e2);
        assert!(
            !e2.firmware_cc64 && !e2.piano_a.firmware_soft_pedal && !e2.piano_b.firmware_soft_pedal
        );
        let back = from_args_no_env(&args(&[
            "--legacy-pedal-cc64",
            "--firmware-pedal-cc64",
            "--legacy-piano-soft-pedal",
            "--firmware-piano-soft-pedal",
        ]))
        .unwrap();
        assert!(
            !back.pedal_cc64 && !back.piano_soft_pedal,
            "the legacy flags win over the firmware flags"
        );
        assert!(
            o.piano_pedal_restrike && !o.summary().contains("legacy-piano-pedal-restrike"),
            "the pedal re-strike hold is the default since D282"
        );
        assert!(
            e.piano_a.firmware_pedal_restrike
                && FirmwareOptions::firmware_all().piano_pedal_restrike
                && !FirmwareOptions::legacy_all().piano_pedal_restrike
        );
        let restrike = from_args_no_env(&args(&["--legacy-piano-pedal-restrike"])).unwrap();
        assert!(
            !restrike.piano_pedal_restrike
                && restrike.summary().contains("legacy-piano-pedal-restrike")
        );
        let wins = from_args_no_env(&args(&[
            "--firmware-piano-pedal-restrike",
            "--legacy-piano-pedal-restrike",
        ]))
        .unwrap();
        assert!(!wins.piano_pedal_restrike, "the legacy flag wins");
        let mut e = Stage4Engine::new(48_000.0);
        restrike.apply_to(&mut e);
        assert!(!e.piano_a.firmware_pedal_restrike && !e.piano_b.firmware_pedal_restrike);
        assert!(!o.piano_string_res, "firmware String Res is opt-in");
        assert!(
            !o.salamander_pedal_noise,
            "the Salamander voicing is opt-in"
        );
        let fit = from_args_no_env(&args(&["--salamander-pedal-noise"])).unwrap();
        assert!(fit.salamander_pedal_noise && fit.summary().contains("salamander-pedal-noise"));
        let mut e = Stage4Engine::new(48_000.0);
        fit.apply_to(&mut e);
        assert!(e.piano_a.salamander_pedal_noise() && e.piano_b.salamander_pedal_noise());
        o.apply_exact(&mut e);
        assert!(
            !e.piano_a.salamander_pedal_noise(),
            "apply_exact switches back"
        );

        assert!(
            !o.classic_pedal_noise,
            "the fitted pedal noise is the default"
        );
        let classic = from_args_no_env(&args(&[
            "--salamander-pedal-noise",
            "--classic-pedal-noise",
        ]))
        .unwrap();
        assert!(classic.summary().contains("classic-pedal-noise"));
        classic.apply_to(&mut e);
        assert!(e.piano_a.classic_pedal_noise() && e.piano_b.classic_pedal_noise());
        o.apply_exact(&mut e);
        assert!(!e.piano_a.classic_pedal_noise() && !e.piano_b.classic_pedal_noise());
        let res = from_args_no_env(&args(&["--firmware-piano-string-res"])).unwrap();
        assert!(res.piano_string_res && res.summary().contains("piano-string-res"));
        let mut e = Stage4Engine::new(48_000.0);
        res.apply_to(&mut e);
        assert!(e.piano_a.firmware_string_res && e.piano_b.firmware_string_res);
        res.apply_exact(&mut e);
        assert!(e.piano_a.firmware_string_res);
        assert!(!o.piano_timbre_gain, "the firmware timbre gain is opt-in");
        let timbre = from_args_no_env(&args(&["--firmware-piano-timbre"])).unwrap();
        assert!(timbre.piano_timbre_gain && timbre.summary().contains("piano-timbre"));
        let mut e = Stage4Engine::new(48_000.0);
        timbre.apply_to(&mut e);
        assert!(e.piano_a.firmware_timbre_gain && e.piano_b.firmware_timbre_gain);
        assert!(!o.piano_chain_scale, "the receiver chain scale is opt-in");
        let chain = from_args_no_env(&args(&["--firmware-piano-chain"])).unwrap();
        assert!(chain.piano_chain_scale && chain.summary().contains("piano-chain"));
        let mut e = Stage4Engine::new(48_000.0);
        chain.apply_to(&mut e);
        assert!(e.piano_a.receiver_chain_scale && e.piano_b.receiver_chain_scale);
        // the FX1 bus word of the default brings the receiver chain with it
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(e.piano_a.receiver_chain_scale);
        from_args_no_env(&args(&["--legacy-piano-fx1"]))
            .unwrap()
            .apply_exact(&mut e);
        assert!(!e.piano_a.receiver_chain_scale);
        assert!(
            o.piano_layer_law,
            "the verified layer law is the default (D281)"
        );
        assert!(!FirmwareOptions::legacy_all().piano_layer_law);
        assert!(FirmwareOptions::firmware_all().piano_layer_law);
        let legacy = from_args_no_env(&args(&["--legacy-piano-layer-law"])).unwrap();
        assert!(!legacy.piano_layer_law && legacy.summary().contains("legacy-piano-layer-law"));
        let both = ["--firmware-piano-layer-law", "--legacy-piano-layer-law"];
        let wins = from_args_no_env(&args(&both)).unwrap();
        assert!(!wins.piano_layer_law, "the legacy flag wins");
        assert!(!FirmwareOptions::default()
            .summary()
            .contains("piano-layer-law"));
        assert!(
            o.synth_layer_law,
            "the verified synth layer law is the default"
        );
        assert!(!o.summary().contains("synth-layer"));
        assert!(!FirmwareOptions::legacy_all().synth_layer_law);
        let sl = from_args_no_env(&args(&["--legacy-synth-layer-law"])).unwrap();
        assert!(!sl.synth_layer_law && sl.summary().contains("legacy-synth-layer"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(
            e.synth_layer_law,
            "the engine default follows the verified law"
        );
        sl.apply_to(&mut e);
        assert!(!e.synth_layer_law);
        let again = from_args_no_env(&args(&["--firmware-synth-layer-law"])).unwrap();
        again.apply_to(&mut e);
        assert!(e.synth_layer_law, "the old opt-in flag stays accepted");
        let mut e = Stage4Engine::new(48_000.0);
        bus.apply_to(&mut e);
        assert!(e.piano_a.firmware_bus_scale && e.piano_b.firmware_bus_scale);
        let all = from_args_no_env(&args(&["--firmware-all"])).unwrap();
        assert_eq!(all, FirmwareOptions::firmware_all());
        assert!(!all.measured_laws);
        let over = from_args_no_env(&args(&[
            "--firmware-all",
            "--tone-source",
            "vox",
            "--legacy-piano-level",
        ]))
        .unwrap();
        assert_eq!(over.tone_source, Some(ToneWheelSource::Vox));
        assert!(!over.piano_firmware_level);
        let legacy = from_args_no_env(&args(&["--firmware-all", "--legacy-all"]));
        assert_eq!(legacy, Ok(FirmwareOptions::legacy_all()));
        assert!(from_args_no_env(&args(&["--tone-source", "bogus"])).is_err());
    }

    #[test]
    fn firmware_master_flags_are_opt_in_only_and_reach_the_bus() {
        let on = FirmwareOptions::from_args(&args(&[
            "--firmware-master-stage",
            "--firmware-master-compressor",
        ]))
        .unwrap();
        assert!(on.master_stage && on.master_compressor);
        assert!(on.summary().contains("master-stage"));
        assert!(on.summary().contains("master-compressor"));
        for o in [
            FirmwareOptions::default(),
            FirmwareOptions::firmware_all(),
            FirmwareOptions::legacy_all(),
        ] {
            assert!(!o.master_stage && !o.master_compressor);
        }
        let render = |o: &FirmwareOptions, exact: bool| {
            let mut e = Stage4Engine::new(48_000.0);
            if exact {
                o.apply_exact(&mut e);
            } else {
                o.apply_to(&mut e);
            }
            let out: Vec<u32> = (0..512)
                .map(|n| {
                    let x = (n as f32 * 0.07).sin() * 0.4;
                    e.master_bus.process_frame([x, -x])[0].to_bits()
                })
                .collect();
            (e.master_bus.firmware_output, out)
        };
        let mut plain = Stage4Engine::new(48_000.0);
        let reference: Vec<u32> = (0..512)
            .map(|n| {
                let x = (n as f32 * 0.07).sin() * 0.4;
                plain.master_bus.process_frame([x, -x])[0].to_bits()
            })
            .collect();
        for exact in [false, true] {
            let (flag, out) = render(&FirmwareOptions::default(), exact);
            assert!(!flag);
            assert_eq!(out, reference, "default master bus unchanged");
            let (flag, out) = render(&on, exact);
            assert!(flag);
            assert_ne!(out, reference);
        }
    }

    #[test]
    fn firmware_velocity_curves_are_opt_in_only() {
        for o in [
            FirmwareOptions::default(),
            FirmwareOptions::firmware_all(),
            FirmwareOptions::legacy_all(),
        ] {
            assert!(!o.velocity_curves);
        }
        let o = FirmwareOptions {
            velocity_curves: true,
            ..FirmwareOptions::default()
        };
        assert!(o.summary().contains("velocity-curves"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_exact(&mut e);
        assert!(e.firmware_velocity_curves);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.firmware_velocity_curves);
    }

    #[test]
    fn firmware_piano_dyn_comp_is_opt_in_only() {
        let on = FirmwareOptions::from_args(&args(&["--firmware-piano-dyn-comp"])).unwrap();
        assert!(on.piano_dyn_comp);
        for o in [
            FirmwareOptions::default(),
            FirmwareOptions::firmware_all(),
            FirmwareOptions::legacy_all(),
        ] {
            assert!(!o.piano_dyn_comp);
        }
        let mut e = Stage4Engine::new(48_000.0);
        on.apply_to(&mut e);
        assert!(e.piano_a.firmware_dyn_comp && e.piano_b.firmware_dyn_comp);
        let mut x = Stage4Engine::new(48_000.0);
        on.apply_exact(&mut x);
        assert!(x.piano_a.firmware_dyn_comp && x.piano_b.firmware_dyn_comp);
    }

    #[test]
    fn apply_to_matches_the_individual_apply_calls() {
        let mut a = Stage4Engine::new(48_000.0);
        let mut b = Stage4Engine::new(48_000.0);
        FirmwareOptions::default().apply_to(&mut a);
        assert_eq!(a.organ_a.tonewheel_source, ToneWheelSource::ModelDefault);
        assert!(!a.synth_a.measured_laws && a.piano_a.firmware_velocity_level);
        FirmwareOptions::firmware_all().apply_to(&mut a);
        apply_firmware_options(
            &mut b,
            Some(ToneWheelSource::Firmware),
            Some(FilterEngine::Firmware),
            true,
        );
        apply_piano_level(&mut b, true);
        apply_synth_chain(&mut b, Some(SynthChain::FirmwareStrip));
        assert_eq!(a.organ_b.tonewheel_source, b.organ_b.tonewheel_source);
        assert_eq!(a.synth_c.filter_engine, b.synth_c.filter_engine);
        assert_eq!(a.synth_c.chain, b.synth_c.chain);
        assert_eq!(a.fx_chains[3].firmware_fx, FirmwareFx::ALL);
        assert!(a.piano_b.firmware_velocity_level);
        let m = FirmwareOptions {
            measured_laws: true,
            ..Default::default()
        };
        m.apply_to(&mut a);
        assert!(a.synth_a.measured_laws && a.synth_b.measured_laws && a.synth_c.measured_laws);
    }

    #[test]
    fn sample_kernel_flag_selects_the_firmware_key_rule_on_every_layer() {
        assert!(FirmwareOptions::default().sample_kernel_key);
        assert!(!FirmwareOptions::default()
            .summary()
            .contains("sample-kernel"));
        let o = FirmwareOptions::from_args(&["--sample-kernel".into(), "key".into()]).unwrap();
        assert!(o.sample_kernel_key);
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.synth_a.sample_kernel_by_key && e.synth_b.sample_kernel_by_key);
        assert!(e.synth_c.sample_kernel_by_key);
        let r = FirmwareOptions::from_args(&["--sample-kernel".into(), "ratio".into()]).unwrap();
        assert!(!r.sample_kernel_key && r.summary().contains("sample-kernel=ratio"));
        r.apply_to(&mut e);
        assert!(!e.synth_a.sample_kernel_by_key && !e.synth_c.sample_kernel_by_key);
        assert!(!FirmwareOptions::legacy_all().sample_kernel_key);
        assert!(FirmwareOptions::firmware_all().sample_kernel_key);
        assert!(parse_sample_kernel("bogus").is_err());
    }

    #[test]
    fn legacy_all_restores_every_default_flip_and_summary_names_each() {
        // the output limiter: on by default and under --firmware-all, off with either opt-out
        assert!(FirmwareOptions::default().output_limiter);
        assert!(FirmwareOptions::firmware_all().output_limiter);
        assert!(!FirmwareOptions::legacy_all().output_limiter);
        let off = from_args_no_env(&args(&["--legacy-output-limiter"])).unwrap();
        assert!(!off.output_limiter && off.summary().contains("legacy-output-limiter"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.master_bus.limiter, "the engine default");
        off.apply_to(&mut e);
        assert!(!e.master_bus.limiter);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(e.master_bus.limiter);
        let o = FirmwareOptions::legacy_all();
        assert!(!o.synth_velocity_fw && !o.piano_touch && !o.firmware_morph && !o.arp_firmware);
        let s = o.summary();
        for flag in [
            "legacy-synth-velocity",
            "legacy-piano-touch",
            "legacy-piano-pedal-voices",
            "legacy-piano-layer-law",
            "legacy-pedal-cc64",
            "legacy-piano-soft-pedal",
            "legacy-morph",
            "legacy-arp",
        ] {
            assert!(s.contains(flag), "summary lacks {flag}: {s}");
        }
        let d = FirmwareOptions::default().summary();
        assert!(
            !d.contains("legacy-piano-touch") && !d.contains("legacy-arp"),
            "{d}"
        );
    }

    #[test]
    fn the_firmware_pedal_gain_is_the_default_and_legacy_opts_out() {
        assert!(FirmwareOptions::default().pedal_gain_law);
        assert!(FirmwareOptions::firmware_all().pedal_gain_law);
        assert!(!FirmwareOptions::legacy_all().pedal_gain_law);
        let off = from_args_no_env(&args(&["--legacy-pedal-gain"])).unwrap();
        assert!(!off.pedal_gain_law && off.summary().contains("legacy-pedal-gain"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(!e.pedals.legacy_gain);
        off.apply_to(&mut e);
        assert!(e.pedals.legacy_gain);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.pedals.legacy_gain);
    }

    #[test]
    fn a_salamander_flag_overrides_the_legacy_preset() {
        let args: Vec<String> = ["--legacy-all", "--salamander-pedal-noise"]
            .map(String::from)
            .to_vec();
        let o = FirmwareOptions::from_args_with_env(&args, None).unwrap();
        assert!(o.salamander_pedal_noise && !o.classic_pedal_noise);
    }

    #[test]
    fn applying_the_same_options_again_keeps_the_classic_tail() {
        let o = FirmwareOptions {
            salamander_pedal_noise: true,
            classic_pedal_noise: true,
            ..FirmwareOptions::default()
        };
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_exact(&mut e);
        e.piano_a.set_damper_pedal(true, 127);
        e.piano_a.render_frame();
        o.apply_exact(&mut e);
        assert!((0..480).any(|_| e.piano_a.render_frame() != [0.0, 0.0]));
    }

    #[test]
    fn legacy_all_restores_the_classic_pedal_noise() {
        let o = FirmwareOptions::legacy_all();
        assert!(o.classic_pedal_noise && o.summary().contains("classic-pedal-noise"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.piano_a.classic_pedal_noise() && e.piano_b.classic_pedal_noise());
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.piano_a.classic_pedal_noise() && !e.piano_b.classic_pedal_noise());
    }

    #[test]
    fn the_firmware_tap_tempo_is_the_default_and_legacy_opts_out() {
        assert!(FirmwareOptions::default().tap_tempo);
        assert!(!FirmwareOptions::legacy_all().tap_tempo);
        let off = from_args_no_env(&args(&["--legacy-tap-tempo"])).unwrap();
        assert!(!off.tap_tempo && off.summary().contains("legacy-tap-tempo"));
        let mut e = Stage4Engine::new(48_000.0);
        off.apply_to(&mut e);
        assert!(e.pedals.triple.tap.legacy);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.pedals.triple.tap.legacy);
    }

    #[test]
    fn piano_touch_is_the_default_and_legacy_opts_out() {
        assert!(FirmwareOptions::default().piano_touch);
        assert!(FirmwareOptions::firmware_all().piano_touch);
        assert!(!FirmwareOptions::legacy_all().piano_touch);
        assert!(!FirmwareOptions::default()
            .summary()
            .contains("legacy-piano-touch"));
        let off = FirmwareOptions::from_args(&["--legacy-piano-touch".into()]).unwrap();
        assert!(!off.piano_touch && off.summary().contains("legacy-piano-touch"));
        let mut e = Stage4Engine::new(48_000.0);
        off.apply_to(&mut e);
        assert!(!e.piano_a.firmware_touch && !e.piano_b.firmware_touch);
        let on =
            FirmwareOptions::from_args(&["--legacy-all".into(), "--firmware-piano-touch".into()])
                .unwrap();
        assert!(on.piano_touch, "the explicit opt-in flag stays accepted");
        let wins = FirmwareOptions::from_args(&[
            "--firmware-piano-touch".into(),
            "--legacy-piano-touch".into(),
        ])
        .unwrap();
        assert!(!wins.piano_touch, "the legacy flag wins");
    }

    #[test]
    fn synth_velocity_is_the_default_and_reaches_every_synth_layer() {
        assert!(FirmwareOptions::default().synth_velocity_fw);
        assert!(FirmwareOptions::firmware_all().synth_velocity_fw);
        assert!(!FirmwareOptions::legacy_all().synth_velocity_fw);
        assert!(!FirmwareOptions::default()
            .summary()
            .contains("legacy-synth-velocity"));
        let o = FirmwareOptions::from_args(&["--legacy-synth-velocity".into()]).unwrap();
        assert!(!o.synth_velocity_fw && o.summary().contains("legacy-synth-velocity"));
        let on = FirmwareOptions::from_args(&[
            "--legacy-all".into(),
            "--firmware-synth-velocity".into(),
        ])
        .unwrap();
        assert!(on.synth_velocity_fw);
        let mut e = Stage4Engine::new(48_000.0);
        FirmwareOptions::default().apply_to(&mut e);
        assert!(
            e.synth_a.firmware_velocity
                && e.synth_b.firmware_velocity
                && e.synth_c.firmware_velocity
        );
        o.apply_to(&mut e);
        assert!(
            !e.synth_a.firmware_velocity
                && !e.synth_b.firmware_velocity
                && !e.synth_c.firmware_velocity
        );
    }

    #[test]
    fn the_sample_map_gain_is_opt_in_and_reaches_every_synth_layer() {
        assert!(!FirmwareOptions::default().sample_map_gain);
        assert!(!FirmwareOptions::legacy_all().sample_map_gain);
        let e = Stage4Engine::new(48_000.0);
        assert!(!e.synth_a.sample_map_gain && !e.synth_c.sample_map_gain);
        let on = FirmwareOptions::from_args(&["--sample-map-gain".into()]).unwrap();
        assert!(on.sample_map_gain && on.summary().contains("sample-map-gain"));
        let mut e = Stage4Engine::new(48_000.0);
        on.apply_to(&mut e);
        assert!(e.synth_a.sample_map_gain && e.synth_b.sample_map_gain);
        assert!(e.synth_c.sample_map_gain);
    }

    #[test]
    fn sample_deemphasis_is_on_by_default_and_the_legacy_flag_reaches_every_synth_layer() {
        assert!(FirmwareOptions::default().sample_deemphasis);
        assert!(FirmwareOptions::firmware_all().sample_deemphasis);
        assert!(!FirmwareOptions::legacy_all().sample_deemphasis);
        let old = FirmwareOptions::from_args(&["--sample-deemphasis".into()]).unwrap();
        assert!(old.sample_deemphasis, "the opt-in spelling stays accepted");
        let off = FirmwareOptions::from_args(&["--legacy-sample-deemphasis".into()]).unwrap();
        assert!(!off.sample_deemphasis && off.summary().contains("legacy-sample-deemphasis"));
        let mut e = Stage4Engine::new(48_000.0);
        off.apply_to(&mut e);
        assert!(
            !e.synth_a.sample_deemphasis
                && !e.synth_b.sample_deemphasis
                && !e.synth_c.sample_deemphasis
        );
        FirmwareOptions::default().apply_to(&mut e);
        assert!(
            e.synth_a.sample_deemphasis
                && e.synth_b.sample_deemphasis
                && e.synth_c.sample_deemphasis
        );
    }

    #[test]
    fn firmware_sample_pitch_is_the_default_and_the_assumed_parts_stay_opt_in() {
        let on = |e: &Stage4Engine, f: fn(&crate::synth::SynthLayer) -> bool| {
            [f(&e.synth_a), f(&e.synth_b), f(&e.synth_c)]
        };
        let d = FirmwareOptions::default();
        assert!(d.sample_pitch_fw && !d.sample_unison_fw && !d.sample_slots_fw);
        let all = FirmwareOptions::firmware_all();
        assert!(all.sample_pitch_fw && all.sample_loop_fw);
        assert!(!all.sample_unison_fw && !all.sample_slots_fw);
        let mut e = Stage4Engine::new(48_000.0);
        assert_eq!(on(&e, |s| s.sample_pitch_fw), [true; 3], "engine default");
        assert_eq!(on(&e, |s| s.sample_unison_fw), [false; 3]);
        assert_eq!(on(&e, |s| s.sample_slots_fw), [false; 3]);
        for args in [
            &["--sample-pitch", "equal"][..],
            &["--legacy-sample-pitch"],
            &["--legacy-all"],
        ] {
            let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            let o = FirmwareOptions::from_args(&args).unwrap();
            assert!(!o.sample_pitch_fw, "{args:?}");
            assert!(o.summary().contains("sample-pitch=equal"), "{args:?}");
            o.apply_to(&mut e);
            assert_eq!(on(&e, |s| s.sample_pitch_fw), [false; 3], "{args:?}");
            FirmwareOptions::default().apply_exact(&mut e);
            assert_eq!(on(&e, |s| s.sample_pitch_fw), [true; 3]);
        }
        let args = ["--sample-unison-fw", "--sample-octave-slots-fw"].map(String::from);
        let o = FirmwareOptions::from_args(&args).unwrap();
        assert!(o.summary().contains("sample-unison-fw"));
        assert!(o.summary().contains("sample-octave-slots-fw"));
        o.apply_to(&mut e);
        assert_eq!(on(&e, |s| s.sample_unison_fw), [true; 3]);
        assert_eq!(on(&e, |s| s.sample_slots_fw), [true; 3]);
        let back = ["--legacy-all", "--sample-pitch", "fw"].map(String::from);
        assert!(FirmwareOptions::from_args(&back).unwrap().sample_pitch_fw);
        assert!(parse_sample_pitch("bogus").is_err());
    }

    #[test]
    fn synth_knob_laws_are_the_default_and_reach_every_synth_layer() {
        assert!(FirmwareOptions::default().synth_knob_laws);
        assert!(FirmwareOptions::firmware_all().synth_knob_laws);
        assert!(!FirmwareOptions::legacy_all().synth_knob_laws);
        assert!(!FirmwareOptions::default().summary().contains("knob-laws"));
        let o = FirmwareOptions::from_args(&["--no-synth-knob-laws".into()]).unwrap();
        assert!(!o.synth_knob_laws && o.summary().contains("no-knob-laws"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(!e.synth_a.knob_laws);
        FirmwareOptions::default().apply_to(&mut e);
        assert!(e.synth_a.knob_laws && e.synth_b.knob_laws && e.synth_c.knob_laws);
        let on = FirmwareOptions::from_args(&["--legacy-all".into(), "--synth-knob-laws".into()]);
        assert!(on.unwrap().synth_knob_laws, "the flag turns it back on");
    }

    #[test]
    fn no_synth_wave_bank_switches_the_bank_off_and_the_flag_alone_needs_no_image() {
        let o = FirmwareOptions::from_args(&[
            "--synth-wave-bank".into(),
            "--no-synth-wave-bank".into(),
        ])
        .unwrap();
        assert!(!o.synth_wave_bank);
        // a missing image named by the flag is an error, not a silent placeholder
        let err =
            FirmwareOptions::from_args(&["--synth-wave-tables".into(), "Z:/no/such/os.bin".into()])
                .unwrap_err();
        assert!(err.contains("os.bin"));
    }

    #[test]
    fn synth_wave_bank_is_opt_in_and_reaches_every_synth_layer() {
        assert!(!FirmwareOptions::default().synth_wave_bank);
        assert!(!FirmwareOptions::firmware_all().synth_wave_bank);
        assert!(!FirmwareOptions::default().summary().contains("wave-bank"));
        let o = FirmwareOptions::from_args(&["--synth-wave-bank".into()]).unwrap();
        assert!(o.synth_wave_bank && o.summary().contains("wave-bank"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(!e.synth_a.wave_bank);
        o.apply_to(&mut e);
        assert!(e.synth_a.wave_bank && e.synth_b.wave_bank && e.synth_c.wave_bank);
    }

    #[test]
    fn synth_fw_rare_waves_is_opt_in_and_reaches_every_synth_layer() {
        assert!(!FirmwareOptions::default().synth_fw_rare_waves);
        assert!(!FirmwareOptions::firmware_all().synth_fw_rare_waves);
        assert!(!FirmwareOptions::legacy_all().synth_fw_rare_waves);
        let o = FirmwareOptions::from_args(&["--synth-fw-rare-waves".into()]).unwrap();
        assert!(o.synth_fw_rare_waves && o.summary().contains("fw-rare-waves"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.synth_a.fw_rare_waves && e.synth_b.fw_rare_waves && e.synth_c.fw_rare_waves);
    }

    #[test]
    fn the_linear_osc_env_attack_is_opt_in_and_reaches_every_synth_layer() {
        assert!(!FirmwareOptions::default().synth_osc_env_linear_attack);
        assert!(!FirmwareOptions::legacy_all().synth_osc_env_linear_attack);
        let o = FirmwareOptions::from_args(&["--synth-osc-env-linear-attack".into()]).unwrap();
        assert!(o.synth_osc_env_linear_attack && o.summary().contains("osc-env-linear-attack"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.synth_a.osc_env_linear_attack && e.synth_b.osc_env_linear_attack);
        assert!(e.synth_c.osc_env_linear_attack);
    }

    #[test]
    fn synth_fw_shape_is_opt_in_and_reaches_every_synth_layer() {
        assert!(!FirmwareOptions::default().synth_fw_shape);
        assert!(!FirmwareOptions::firmware_all().synth_fw_shape);
        assert!(!FirmwareOptions::legacy_all().synth_fw_shape);
        let o = FirmwareOptions::from_args(&["--synth-fw-shape".into()]).unwrap();
        assert!(o.synth_fw_shape && o.summary().contains("fw-shape"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.synth_a.fw_shape_waves && e.synth_b.fw_shape_waves && e.synth_c.fw_shape_waves);
    }

    #[test]
    fn synth_lfo_clock_is_opt_in_and_reaches_every_synth_layer() {
        assert!(!FirmwareOptions::default().synth_lfo_clock);
        assert!(!FirmwareOptions::firmware_all().synth_lfo_clock);
        assert!(!FirmwareOptions::legacy_all().synth_lfo_clock);
        let o = FirmwareOptions::from_args(&["--synth-lfo-clock".into()]).unwrap();
        assert!(o.synth_lfo_clock && o.summary().contains("synth-lfo-clock"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        for s in [&e.synth_a, &e.synth_b, &e.synth_c] {
            assert!(s.lfo_program_clock);
        }
    }

    #[test]
    fn synth_fw_lfo_gen_is_the_default_and_reaches_every_synth_layer() {
        assert!(FirmwareOptions::default().synth_fw_lfo_gen);
        assert!(FirmwareOptions::firmware_all().synth_fw_lfo_gen);
        assert!(!FirmwareOptions::legacy_all().synth_fw_lfo_gen);
        let o = FirmwareOptions::from_args(&["--legacy-synth-fw-lfo-gen".into()]).unwrap();
        assert!(!o.synth_fw_lfo_gen && o.summary().contains("legacy-synth-fw-lfo-gen"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.synth_a.fw_lfo_gen && e.synth_b.fw_lfo_gen && e.synth_c.fw_lfo_gen);
        o.apply_to(&mut e);
        assert!(!e.synth_a.fw_lfo_gen && !e.synth_b.fw_lfo_gen && !e.synth_c.fw_lfo_gen);
    }

    #[test]
    fn synth_fm_phases_is_opt_in() {
        let off = FirmwareOptions::default();
        assert!(!off.synth_fm_phases && !off.summary().contains("fm-phases"));
        let on = FirmwareOptions::from_args(&["--synth-fm-phases".into()]).unwrap();
        assert!(on.synth_fm_phases && on.summary().contains("fm-phases"));
        let mut e = Stage4Engine::new(48_000.0);
        on.apply_to(&mut e);
        assert!(e.synth_a.fm_note_phases && e.synth_c.fm_note_phases);
    }

    #[test]
    fn synth_fw_fm_is_on_by_default_and_has_a_legacy_opt_out() {
        assert!(FirmwareOptions::default().synth_fw_fm);
        assert!(FirmwareOptions::firmware_all().synth_fw_fm);
        assert!(!FirmwareOptions::legacy_all().synth_fw_fm);
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.synth_a.fw_fm_voice);
        for flag in ["--legacy-synth-fw-fm", "--no-synth-fw-fm", "--legacy-all"] {
            let off = FirmwareOptions::from_args(&[flag.into()]).unwrap();
            assert!(!off.synth_fw_fm, "{flag}");
            off.apply_to(&mut e);
            assert!(!e.synth_a.fw_fm_voice && !e.synth_b.fw_fm_voice && !e.synth_c.fw_fm_voice);
        }
        let on = FirmwareOptions::from_args(&["--synth-fw-fm".into()]).unwrap();
        on.apply_to(&mut e);
        assert!(e.synth_a.fw_fm_voice && e.synth_b.fw_fm_voice && e.synth_c.fw_fm_voice);
    }

    #[test]
    fn settled_rates_flag_reaches_every_synth_layer() {
        let o = FirmwareOptions::from_args(&["--synth-settled-rates".into()]).unwrap();
        assert!(o.synth_settled_rates && o == FirmwareOptions::from_args(&[]).unwrap());
        let off = FirmwareOptions::from_args(&["--legacy-synth-settled-rates".into()]).unwrap();
        assert!(!off.synth_settled_rates);
        assert!(off.summary().contains("legacy-synth-settled-rates"));
        let mut e = Stage4Engine::new(48_000.0);
        off.apply_to(&mut e);
        assert!(!e.synth_a.settled_rates && !e.synth_c.settled_rates);
        o.apply_to(&mut e);
        assert!(e.synth_a.settled_rates && e.synth_b.settled_rates && e.synth_c.settled_rates);
    }

    #[test]
    fn fw_adr_law_flag_reaches_every_synth_layer() {
        let o = FirmwareOptions::from_args(&["--synth-fw-adr-law".into()]).unwrap();
        assert!(o.synth_fw_adr_law && o.summary().contains("fw-adr-law"));
        assert!(!FirmwareOptions::default().synth_fw_adr_law);
    }

    #[test]
    fn noise_row_oracle_flag_is_opt_in_and_reaches_every_synth_layer() {
        let d = FirmwareOptions::default();
        assert!(!d.synth_noise_row_oracle && !d.summary().contains("noise-row-oracle"));
        let o = FirmwareOptions::from_args(&["--synth-noise-row-oracle".into()]).unwrap();
        assert!(o.synth_noise_row_oracle && o.summary().contains("noise-row-oracle"));
        let (mut a, mut b) = (Stage4Engine::new(48_000.0), Stage4Engine::new(48_000.0));
        d.apply_to(&mut a);
        o.apply_to(&mut b);
        let row = |e: &Stage4Engine, l: usize| {
            let s = [&e.synth_a, &e.synth_b, &e.synth_c][l];
            s.p_table.unwrap().block(PWave::Noise).gain
        };
        for l in 0..3 {
            assert!((row(&a, l) - 0.4).abs() < 1e-6, "D22 row stays the default");
            assert!(
                (row(&b, l) - 1.0).abs() < 1e-6,
                "layer {l} takes the oracle row"
            );
        }
    }

    #[test]
    fn osc_env_morph_flag_is_the_default_and_the_legacy_flag_turns_it_off() {
        // D322: default on, also in --firmware-all; --legacy-all and the opt-out clear it.
        let d = FirmwareOptions::default();
        assert!(d.synth_osc_env_morph && FirmwareOptions::firmware_all().synth_osc_env_morph);
        assert!(!FirmwareOptions::legacy_all().synth_osc_env_morph);
        assert!(!d.summary().contains("osc-env-morph"));
        let o = FirmwareOptions::from_args(&["--synth-osc-env-morph".into()]).unwrap();
        assert!(o.synth_osc_env_morph, "the old opt-in flag stays accepted");
        let l = FirmwareOptions::from_args(&["--legacy-synth-osc-env-morph".into()]).unwrap();
        assert!(!l.synth_osc_env_morph && l.summary().contains("legacy-osc-env-morph"));
        let mut e = Stage4Engine::new(48_000.0);
        d.apply_to(&mut e);
        assert!(e.synth_osc_env_morph);
        let mut e = Stage4Engine::new(48_000.0);
        l.apply_to(&mut e);
        assert!(!e.synth_osc_env_morph);
    }

    #[test]
    fn fw_env_law_flag_reaches_every_synth_layer() {
        let o = FirmwareOptions::from_args(&["--synth-fw-env-law".into()]).unwrap();
        assert!(o.synth_fw_env_law && o.summary().contains("fw-env-law"));
        assert!(!FirmwareOptions::default().synth_fw_env_law);
    }

    #[test]
    fn fw_env_law_ladder_is_the_default_and_the_legacy_flags_opt_out() {
        let d = FirmwareOptions::default();
        assert!(d.synth_fw_env_law_ladder && !d.summary().contains("fw-env-law-ladder"));
        assert!(FirmwareOptions::firmware_all().synth_fw_env_law_ladder);
        for flag in ["--legacy-synth-fw-env-law-ladder", "--legacy-all"] {
            let o = FirmwareOptions::from_args(&[flag.into()]).unwrap();
            assert!(!o.synth_fw_env_law_ladder, "{flag}");
        }
        let o = FirmwareOptions::from_args(&["--legacy-synth-fw-env-law-ladder".into()]).unwrap();
        assert!(o.summary().contains("legacy-fw-env-law-ladder"));
        let mut e = Stage4Engine::new(48_000.0);
        d.apply_to(&mut e);
        assert!(e.synth_a.fw_env_law_ladder && e.synth_b.fw_env_law_ladder);
        assert!(e.synth_c.fw_env_law_ladder);
    }

    #[test]
    fn stage3_has_a_legacy_opt_out_and_unison_gain_is_opt_in() {
        let d = FirmwareOptions::default();
        assert!(d.synth_stage3 && d.synth_unison_gain_milli.is_none());
        let no3 = FirmwareOptions::from_args(&["--legacy-synth-stage3".into()]).unwrap();
        assert!(!no3.synth_stage3 && no3.summary().contains("legacy-synth-stage3"));
        assert!(d.synth_knob_words && FirmwareOptions::firmware_all().synth_knob_words);
        let off = FirmwareOptions::from_args(&["--legacy-synth-knob-words".into()]).unwrap();
        assert!(!off.synth_knob_words);
        assert!(off.summary().contains("legacy-synth-knob-words"));
        let mut k = Stage4Engine::new(48_000.0);
        assert!(k.synth_a.knob_words);
        off.apply_to(&mut k);
        assert!(!k.synth_a.knob_words);
        d.apply_to(&mut k);
        assert!(k.synth_a.knob_words && k.synth_b.knob_words && k.synth_c.knob_words);
        let o = FirmwareOptions::from_args(&[
            "--synth-stage3".into(),
            "--synth-unison-gain".into(),
            "1.414".into(),
            "--synth-unison-weights".into(),
        ])
        .unwrap();
        let s = o.summary();
        assert!(s.contains("synth-unison-gain=1.414") && !s.contains("stage3"));
        assert!(!s.contains("unison-weights"), "the default");
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.synth_a.fw_stage3 && e.synth_a.unison_gain == 1.0);
        no3.apply_to(&mut e);
        assert!(!e.synth_a.fw_stage3 && !e.synth_c.fw_stage3);
        o.apply_to(&mut e);
        assert!(e.synth_a.fw_stage3 && e.synth_c.fw_stage3);
        assert!(e.synth_a.unison_fw_weights && e.synth_c.unison_fw_weights);
        assert_eq!(e.synth_b.unison_gain, 1.414);
        assert!(FirmwareOptions::from_args(&["--synth-unison-gain".into(), "x".into()]).is_err());
        assert!(FirmwareOptions::from_args(&["--synth-unison-gain".into(), "99".into()]).is_err());
    }

    #[test]
    fn synth_fw_lfo_law_is_the_default_and_the_flags_opt_out() {
        // D326: the firmware cutoff LFO law is on by default, the legacy flags and `--legacy-all` turn it off.
        let d = FirmwareOptions::from_args(&[]).unwrap();
        assert!(d.synth_fw_lfo_law && !d.summary().contains("legacy-lfo-law"));
        assert!(FirmwareOptions::firmware_all().synth_fw_lfo_law);
        assert!(!FirmwareOptions::legacy_all().synth_fw_lfo_law);
        for flag in ["--legacy-synth-lfo-law", "--no-synth-fw-lfo-law"] {
            let o = FirmwareOptions::from_args(&[flag.into()]).unwrap();
            assert!(
                !o.synth_fw_lfo_law && o.summary().contains("legacy-lfo-law"),
                "{flag}"
            );
            let mut e = Stage4Engine::new(48_000.0);
            o.apply_to(&mut e);
            assert!(!e.synth_a.fw_lfo_law && !e.synth_b.fw_lfo_law && !e.synth_c.fw_lfo_law);
        }
        let mut e = Stage4Engine::new(48_000.0);
        d.apply_to(&mut e);
        assert!(e.synth_a.fw_lfo_law && e.synth_b.fw_lfo_law && e.synth_c.fw_lfo_law);
        // the old opt-in spelling stays accepted
        assert!(
            FirmwareOptions::from_args(&["--synth-fw-lfo-law".into()])
                .unwrap()
                .synth_fw_lfo_law
        );
    }

    #[test]
    fn synth_fw_osc_ctrl_is_on_by_default_and_the_legacy_flag_reaches_every_synth_layer() {
        assert!(FirmwareOptions::default().synth_fw_osc_ctrl);
        assert!(FirmwareOptions::firmware_all().synth_fw_osc_ctrl);
        assert!(!FirmwareOptions::legacy_all().synth_fw_osc_ctrl);
        let old = FirmwareOptions::from_args(&["--synth-fw-osc-ctrl".into()]).unwrap();
        assert!(old.synth_fw_osc_ctrl, "the opt-in spelling stays accepted");
        let off = FirmwareOptions::from_args(&["--legacy-synth-fw-osc-ctrl".into()]).unwrap();
        assert!(!off.synth_fw_osc_ctrl && off.summary().contains("legacy-synth-fw-osc-ctrl"));
        let mut e = Stage4Engine::new(48_000.0);
        off.apply_to(&mut e);
        assert!(!e.synth_a.fw_osc_ctrl && !e.synth_b.fw_osc_ctrl && !e.synth_c.fw_osc_ctrl);
        FirmwareOptions::default().apply_to(&mut e);
        assert!(e.synth_a.fw_osc_ctrl && e.synth_b.fw_osc_ctrl && e.synth_c.fw_osc_ctrl);
    }

    #[test]
    fn legacy_ladder_step_is_opt_in_and_reaches_every_synth_layer() {
        // D337: the host-rate independent ladder is the default, the old stepping is the opt-out.
        let d = FirmwareOptions::default();
        assert!(!d.synth_legacy_ladder_step && !d.summary().contains("legacy-ladder-step"));
        assert!(!FirmwareOptions::firmware_all().synth_legacy_ladder_step);
        let o = FirmwareOptions::from_args(&["--legacy-synth-ladder-step".into()]).unwrap();
        assert!(o.synth_legacy_ladder_step && o.summary().contains("legacy-ladder-step"));
        assert!(
            !o.synth_ladder_rate,
            "the exact pole would ignore the stepping"
        );
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.synth_a.fw_ladder_host_rate);
        o.apply_to(&mut e);
        assert!(!e.synth_a.fw_ladder_host_rate && !e.synth_b.fw_ladder_host_rate);
        assert!(!e.synth_c.fw_ladder_host_rate);
    }

    #[test]
    fn synth_ladder_rate_is_the_default_and_the_legacy_flag_opts_out() {
        // D363: the exact host-rate pole of the Ladder24 law is the default (opt-in in D336).
        let d = FirmwareOptions::default();
        assert!(d.synth_ladder_rate && !d.summary().contains("legacy-ladder-rate"));
        assert!(FirmwareOptions::firmware_all().synth_ladder_rate);
        assert!(!FirmwareOptions::legacy_all().synth_ladder_rate);
        let o = FirmwareOptions::from_args(&["--legacy-synth-ladder-rate".into()]).unwrap();
        assert!(!o.synth_ladder_rate && o.summary().contains("legacy-ladder-rate"));
        // the old opt-in spelling stays accepted, also on top of --legacy-all
        let l = FirmwareOptions::from_args(&["--legacy-all".into(), "--synth-ladder-rate".into()])
            .unwrap();
        assert!(l.synth_ladder_rate);
        let mut e = Stage4Engine::new(48_000.0);
        assert!(!e.synth_a.fw_ladder_rate);
        d.apply_to(&mut e);
        assert!(e.synth_a.fw_ladder_rate && e.synth_b.fw_ladder_rate && e.synth_c.fw_ladder_rate);
        o.apply_to(&mut e);
        assert!(
            !e.synth_a.fw_ladder_rate && !e.synth_b.fw_ladder_rate && !e.synth_c.fw_ladder_rate
        );
    }

    #[test]
    fn synth_osc_pre_filter_is_the_default_and_the_legacy_flag_opts_out() {
        // D363: the 0.25 oscillator constant ahead of the filter is the default (opt-in in D340).
        let d = FirmwareOptions::default();
        assert!(d.synth_osc_pre_filter && !d.summary().contains("legacy-osc-pre-filter"));
        assert!(FirmwareOptions::firmware_all().synth_osc_pre_filter);
        assert!(!FirmwareOptions::legacy_all().synth_osc_pre_filter);
        let o = FirmwareOptions::from_args(&["--legacy-synth-osc-pre-filter".into()]).unwrap();
        assert!(!o.synth_osc_pre_filter && o.summary().contains("legacy-osc-pre-filter"));
        let l =
            FirmwareOptions::from_args(&["--legacy-all".into(), "--synth-osc-pre-filter".into()])
                .unwrap();
        assert!(l.synth_osc_pre_filter);
        let mut e = Stage4Engine::new(48_000.0);
        assert!(!e.synth_a.fw_osc_pre_filter);
        d.apply_to(&mut e);
        assert!(
            e.synth_a.fw_osc_pre_filter
                && e.synth_b.fw_osc_pre_filter
                && e.synth_c.fw_osc_pre_filter
        );
        o.apply_to(&mut e);
        assert!(
            !e.synth_a.fw_osc_pre_filter
                && !e.synth_b.fw_osc_pre_filter
                && !e.synth_c.fw_osc_pre_filter
        );
    }

    #[test]
    fn synth_ladder_law_is_the_default_and_the_flags_opt_out() {
        // D276 (accepted 2026-12-01): on by default, `--no-synth-ladder-law` / `--legacy-...` turn it off.
        let d = FirmwareOptions::from_args(&[]).unwrap();
        assert!(d.synth_ladder_law && !d.summary().contains("no-ladder-law"));
        assert!(FirmwareOptions::default().synth_ladder_law);
        assert!(FirmwareOptions::firmware_all().synth_ladder_law);
        assert!(!FirmwareOptions::legacy_all().synth_ladder_law);
        for flag in ["--no-synth-ladder-law", "--legacy-synth-ladder-law"] {
            let o = FirmwareOptions::from_args(&[flag.into()]).unwrap();
            assert!(
                !o.synth_ladder_law && o.summary().contains("no-ladder-law"),
                "{flag}"
            );
        }
        // the old opt-in spelling stays accepted and is a no-op on the default
        let o = FirmwareOptions::from_args(&["--synth-ladder-law".into()]).unwrap();
        assert!(o.synth_ladder_law);
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.synth_a.fw_ladder_law);
        FirmwareOptions::from_args(&["--no-synth-ladder-law".into()])
            .unwrap()
            .apply_to(&mut e);
        assert!(!e.synth_a.fw_ladder_law && !e.synth_b.fw_ladder_law && !e.synth_c.fw_ladder_law);
        d.apply_to(&mut e);
        assert!(e.synth_a.fw_ladder_law && e.synth_b.fw_ladder_law && e.synth_c.fw_ladder_law);
    }

    #[test]
    fn synth_oracle_preset_is_opt_in_and_bundles_the_coupled_rows_and_unison_weights() {
        let d = FirmwareOptions::default();
        assert!(d.synth_unison_weights && !d.synth_fw_env_law);
        assert_ne!(d.synth_p, Some(PSpec::Coupled));
        let o = FirmwareOptions::from_args(&["--synth-oracle".into()]).unwrap();
        assert_eq!(o.synth_p, Some(PSpec::Coupled));
        assert!(o.synth_unison_weights);
        assert!(o.summary().contains("Coupled"));
        // individual flags override the preset
        let p = FirmwareOptions::from_args(&[
            "--synth-oracle".into(),
            "--synth-p".into(),
            "fitted".into(),
        ])
        .unwrap();
        assert_eq!(p.synth_p, Some(PSpec::Fitted));
        assert!(p.synth_unison_weights);
        assert_eq!(
            FirmwareOptions::from_args(&["--synth-p".into(), "coupled".into()])
                .unwrap()
                .synth_p,
            Some(PSpec::Coupled)
        );
    }

    #[test]
    fn synth_fw_cutoff_is_on_by_default_and_has_a_legacy_opt_out() {
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.synth_a.fw_cutoff && e.synth_b.fw_cutoff && e.synth_c.fw_cutoff);
        let d = FirmwareOptions::default();
        assert!(d.synth_fw_cutoff && FirmwareOptions::firmware_all().synth_fw_cutoff);
        // The separate envelope law switch is not part of this flip.
        assert!(!d.synth_fw_env_law);
        assert!(!FirmwareOptions::legacy_all().synth_fw_cutoff);
        let o = FirmwareOptions::from_args(&["--legacy-synth-fw-cutoff".into()]).unwrap();
        assert!(!o.synth_fw_cutoff);
        assert!(o.summary().contains("legacy-synth-fw-cutoff"));
        o.apply_to(&mut e);
        assert!(!e.synth_a.fw_cutoff && !e.synth_b.fw_cutoff && !e.synth_c.fw_cutoff);
    }

    #[test]
    fn synth_filter_gain_is_opt_in_selects_the_oracle_rows_and_reaches_the_layers() {
        let d = FirmwareOptions::default();
        assert!(!d.synth_filter_gain);
        assert_ne!(d.synth_p, Some(PSpec::OracleRows));
        let o = FirmwareOptions::from_args(&["--synth-filter-gain".into()]).unwrap();
        assert!(o.synth_filter_gain);
        assert_eq!(o.synth_p, Some(PSpec::OracleRows));
        assert!(o.summary().contains("filter-gain"));
        let later = FirmwareOptions::from_args(&[
            "--synth-filter-gain".into(),
            "--synth-p".into(),
            "fitted".into(),
        ])
        .unwrap();
        assert_eq!(later.synth_p, Some(PSpec::Fitted));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(!e.synth_a.filter_type_gain);
        o.apply_to(&mut e);
        assert!(
            e.synth_a.filter_type_gain && e.synth_b.filter_type_gain && e.synth_c.filter_type_gain
        );
    }

    #[test]
    fn synth_super_lp24_is_opt_in_and_reaches_the_layers() {
        assert_eq!(FirmwareOptions::default().synth_super_lp24_milli, None);
        let o = FirmwareOptions::from_args(&["--synth-super-lp24".into(), "2.2".into()]).unwrap();
        assert_eq!(o.synth_super_lp24_milli, Some(2200));
        assert!(o.summary().contains("synth-super-lp24=2.200"));
        let mut e = Stage4Engine::new(48_000.0);
        assert_eq!(e.synth_a.super_lp24_scale, None);
        o.apply_to(&mut e);
        assert_eq!(e.synth_a.super_lp24_scale, Some(2.2));
        assert_eq!(e.synth_c.super_lp24_scale, Some(2.2));
        assert!(FirmwareOptions::from_args(&["--synth-super-lp24".into(), "x".into()]).is_err());
        assert!(FirmwareOptions::from_args(&["--synth-super-lp24".into(), "99".into()]).is_err());
    }

    #[test]
    fn synth_filter_law_is_opt_in_and_reaches_the_layers() {
        assert_eq!(FirmwareOptions::default().synth_filter_law_milli, None);
        assert_eq!(FirmwareOptions::firmware_all().synth_filter_law_milli, None);
        let o =
            FirmwareOptions::from_args(&["--synth-filter-law".into(), "1.0147".into()]).unwrap();
        assert_eq!(o.synth_filter_law_milli, Some(1015));
        assert!(o.summary().contains("synth-filter-law=1.015"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert_eq!(e.synth_a.fw_filter_law, Some(1.015));
        assert_eq!(e.synth_c.fw_filter_law, Some(1.015));
        assert!(FirmwareOptions::default().synth_fw_resonance);
        // D327: the pass smoother is a default flip; `--legacy-synth-res-smooth` opts out
        assert!(FirmwareOptions::default().synth_res_smooth);
        assert!(FirmwareOptions::firmware_all().synth_res_smooth);
        assert!(!FirmwareOptions::legacy_all().synth_res_smooth);
        let sm = FirmwareOptions::from_args(&["--synth-res-smooth".into()]).unwrap();
        assert!(sm.synth_res_smooth && !sm.summary().contains("legacy-res-smooth"));
        let off = FirmwareOptions::from_args(&["--legacy-synth-res-smooth".into()]).unwrap();
        assert!(!off.synth_res_smooth && off.summary().contains("legacy-res-smooth"));
        let mut e0 = Stage4Engine::new(48_000.0);
        off.apply_to(&mut e0);
        assert!(!e0.synth_a.fw_res_smooth);
        let mut e = Stage4Engine::new(48_000.0);
        sm.apply_to(&mut e);
        assert!(e.synth_a.fw_res_smooth && e.synth_b.fw_res_smooth && e.synth_c.fw_res_smooth);
        assert!(FirmwareOptions::firmware_all().synth_fw_resonance);
        assert!(!FirmwareOptions::legacy_all().synth_fw_resonance);
        let r = FirmwareOptions::from_args(&["--legacy-synth-resonance".into()]).unwrap();
        assert!(!r.synth_fw_resonance && r.summary().contains("legacy-resonance"));
        let mut e = Stage4Engine::new(48_000.0);
        FirmwareOptions::default().apply_to(&mut e);
        assert!(e.synth_b.fw_resonance && e.synth_b.fw_filter_law.is_none());
        r.apply_to(&mut e);
        assert!(!e.synth_b.fw_resonance && !e.synth_a.fw_resonance && !e.synth_c.fw_resonance);
        assert!(FirmwareOptions::from_args(&["--synth-filter-law".into(), "x".into()]).is_err());
        assert!(FirmwareOptions::from_args(&["--synth-filter-law".into(), "99".into()]).is_err());
    }

    #[test]
    fn synth_fw_filter_is_a_shortcut_for_the_measured_chain() {
        let o = FirmwareOptions::from_args(&["--synth-fw-filter".into()]).unwrap();
        assert_eq!(o.synth_filter_law_milli, Some(SYNTH_FW_FILTER_UNIT_MILLI));
        assert!(o.synth_stages && o.summary().contains("synth-filter-law=1.015"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert_eq!(e.synth_b.fw_filter_law, Some(1.015));
        // D276: the shortcut keeps the pole-matching ladder path it was scored with, the law joins by flag
        assert!(!o.synth_ladder_law && o.summary().contains("no-ladder-law"));
        let both =
            FirmwareOptions::from_args(&["--synth-fw-filter".into(), "--synth-ladder-law".into()])
                .unwrap();
        assert!(both.synth_ladder_law);
        // an explicit unit wins, the default stays off
        let o2 = FirmwareOptions::from_args(&[
            "--synth-fw-filter".into(),
            "--synth-filter-law".into(),
            "0.5074".into(),
        ])
        .unwrap();
        assert_eq!(o2.synth_filter_law_milli, Some(507));
        assert_eq!(FirmwareOptions::default().synth_filter_law_milli, None);
    }

    #[test]
    fn no_synth_stages_flag_turns_the_stage_oscillators_off() {
        let o = FirmwareOptions::from_args(&["--no-synth-stages".into()]).unwrap();
        assert!(!o.synth_stages && o.summary().contains("no-stages"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.synth_a.strip_stages, "the stages are the default (D22)");
        o.apply_to(&mut e);
        assert!(!e.synth_a.strip_stages && !e.synth_c.strip_stages);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(e.synth_b.strip_stages);
        assert!(!FirmwareOptions::legacy_all().synth_stages);
    }

    #[test]
    fn synth_shape_flag_sets_the_strip_shape_word() {
        let args: Vec<String> = ["--synth-shape", "0.25"].map(String::from).to_vec();
        let o = FirmwareOptions::from_args(&args).unwrap();
        assert_eq!(o.synth_shape_milli, Some(250));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert_eq!(e.synth_b.strip_shape, Some(0.25));
        FirmwareOptions::default().apply_exact(&mut e);
        assert_eq!(e.synth_b.strip_shape, None);
        assert!(FirmwareOptions::from_args(&["--synth-shape".into(), "x".into()]).is_err());
    }

    #[test]
    fn synth_p_flag_sets_and_clears_the_p_block() {
        let args: Vec<String> = ["--synth-p", "fitted"].map(String::from).to_vec();
        let o = FirmwareOptions::from_args(&args).unwrap();
        assert_eq!(o.synth_p, Some(PSpec::Fitted));
        assert!(o.summary().contains("synth-p"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert_eq!(e.synth_c.p_block, Some(crate::synth::PBlock::FITTED));
        let custom = FirmwareOptions::from_args(&["--synth-p".into(), "1,0,1,0.5,1".into()]);
        assert_eq!(
            custom.unwrap().synth_p,
            Some(PSpec::Custom([1000, 0, 1000, 500, 1000]))
        );
        FirmwareOptions::default().apply_exact(&mut e);
        assert_eq!(e.synth_c.p_block, None);
        assert_eq!(e.synth_c.p_table, Some(crate::synth::PTable::FITTED));
        assert!(FirmwareOptions::from_args(&["--synth-p".into(), "x".into()]).is_err());
        assert_eq!(
            FirmwareOptions::firmware_all().synth_p,
            FirmwareOptions::default().synth_p,
            "the table is the default"
        );
        let off = FirmwareOptions::from_args(&["--synth-p".into(), "off".into()]).unwrap();
        assert_eq!(off.synth_p, None);
        off.apply_to(&mut e);
        assert_eq!((e.synth_a.p_block, e.synth_a.p_table), (None, None));
        let table =
            FirmwareOptions::from_args(&["--synth-p".into(), "table:saw=1/0/1/.5/1".into()])
                .unwrap();
        table.apply_to(&mut e);
        let row = e
            .synth_a
            .p_table
            .unwrap()
            .block(crate::synth::PWave::PureSaw);
        assert_eq!((row.gain, row.cutoff_scale), (1.0, 1.0));
    }

    #[test]
    fn apply_exact_round_trips_back_to_the_defaults() {
        let mut e = Stage4Engine::new(48_000.0);
        let on = FirmwareOptions {
            measured_laws: true,
            b3_tail: Some(false),
            farfisa_processor: None,
            b3_bass_processor: None,
            b3_bass_exact: None,
            b3_bass_leak: None,
            percussion_b3_only: None,
            b3_percussion_soft_dry: false,
            b3_top_fold: false,
            leslie_rotor_period: false,
            b3_percussion_gain: None,
            b3_percussion_envelope: None,
            b3_processor: None,
            b3_processor_fast: None,
            b3_voice_alloc: None,
            pipe2_wave: None,
            b3_scanner: None,
            b3_scanner_only: None,
            farfisa_vibrato: None,
            pipe_vibrato: None,
            ..FirmwareOptions::firmware_all()
        };
        on.apply_exact(&mut e);
        assert_eq!(e.synth_b.filter_engine, FilterEngine::Firmware);
        assert!(e.synth_c.measured_laws && e.piano_a.firmware_velocity_level);
        FirmwareOptions::default().apply_exact(&mut e);
        assert_eq!(e.organ_a.tonewheel_source, ToneWheelSource::ModelDefault);
        assert_eq!(e.synth_a.filter_engine, FilterEngine::Zdf);
        assert_eq!(e.synth_a.chain, SynthChain::FirmwareStrip);
        assert!(e.synth_a.strip_stages && e.synth_a.p_table.is_some());
        assert_eq!(e.fx_chains[0].firmware_fx, FirmwareFx::DEFAULT);
        assert!(!e.synth_a.measured_laws && e.piano_b.firmware_velocity_level);
        FirmwareOptions::legacy_all().apply_exact(&mut e);
        assert!(!e.piano_a.firmware_velocity_level && !e.piano_b.firmware_velocity_level);
        assert_eq!(e.synth_a.chain, SynthChain::Legacy);
        assert!(!e.synth_a.strip_stages && e.synth_a.p_table.is_none());
    }

    #[test]
    fn legacy_reverb_restores_the_engine_fdn_and_the_firmware_reverb_is_the_default() {
        // D410: the reverb ports are in the default; `--legacy-reverb` (alias `--engine-reverb`)
        // restores the D173 set and wins over `--firmware-reverb` in either order.
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.fx_chains.iter().all(|c| c.firmware_fx.reverb));
        let o = FirmwareOptions::from_args(&args(&["--legacy-reverb"])).unwrap();
        assert!(!o.fx.reverb && !o.fx.reverb_mix && o.fx.ports_on().len() == 6);
        assert_eq!(o.fx, FirmwareFx::PARITY);
        assert!(o.summary().contains("legacy-reverb"), "{}", o.summary());
        o.apply_to(&mut e);
        assert!(e.fx_chains.iter().all(|c| !c.firmware_fx.reverb
            && !c.firmware_fx.reverb_mix
            && c.firmware_fx.delay_laws));
        FirmwareOptions::default().apply_to(&mut e);
        assert!(e.fx_chains.iter().all(|c| c.firmware_fx.reverb));
        for a in [
            ["--engine-reverb", "--firmware-reverb"],
            ["--firmware-reverb", "--legacy-reverb"],
        ] {
            let o = FirmwareOptions::from_args(&args(&a)).unwrap();
            assert_eq!(o.fx, FirmwareFx::PARITY, "{a:?}");
        }
        assert_eq!(
            FirmwareOptions::legacy_all().fx,
            FirmwareFx::LEGACY,
            "--legacy-all keeps the engine reverb too"
        );
    }

    #[test]
    fn firmware_reverb_flag_switches_only_the_reverb() {
        let o = from_args_no_env(&args(&["--firmware-reverb"])).unwrap();
        assert!(o.fx.reverb && o.fx.ports_on().len() == 8 && o.fx.reverb_mix);
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.fx_chains.iter().all(|c| c.firmware_fx.reverb));
        assert!(
            e.fx_chains.iter().all(|c| c.firmware_fx.delay_laws),
            "PARITY ports stay on (D173)"
        );
        assert_eq!(
            o.summary(),
            "defaults",
            "the reverb is a default since D410"
        );
        o.apply_exact(&mut e);
        assert!(e
            .fx_chains
            .iter()
            .all(|c| c.firmware_fx.reverb && c.firmware_fx.compressor));
        from_args_no_env(&args(&["--legacy-reverb"]))
            .unwrap()
            .apply_exact(&mut e);
        assert!(e.fx_chains.iter().all(|c| !c.firmware_fx.reverb));
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(e.fx_chains.iter().all(|c| c.firmware_fx.reverb));
    }

    #[test]
    fn organ_level_flag_selects_the_output_level_law() {
        let o = FirmwareOptions::from_args(&args(&["--organ-level", "firmware"])).unwrap();
        assert_eq!(o.organ_level, OutputLevel::Firmware);
        let c = FirmwareOptions::from_args(&args(&["--organ-level", "chain"])).unwrap();
        assert_eq!(c.organ_level, OutputLevel::Chain);
        assert_eq!(FirmwareOptions::default().organ_level, OutputLevel::Chain);
        assert!(FirmwareOptions::from_args(&args(&["--organ-level", "x"])).is_err());
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert_eq!(e.organ_b.output_level, OutputLevel::Firmware);
        assert!(o.summary().contains("organ-level=Firmware"));
        FirmwareOptions::default().apply_exact(&mut e);
        assert_eq!(e.organ_a.output_level, OutputLevel::Chain);
    }

    #[test]
    fn firmware_routing_is_the_default_and_legacy_routing_turns_it_off() {
        // D73: on by default and in `firmware_all`, off in `legacy_all` and with `--legacy-routing`.
        assert!(FirmwareOptions::default().firmware_routing);
        assert!(FirmwareOptions::firmware_all().firmware_routing);
        assert!(!FirmwareOptions::legacy_all().firmware_routing);
        let o = FirmwareOptions::from_args(&args(&["--firmware-routing"])).unwrap();
        assert_eq!(o, FirmwareOptions::from_args(&[]).unwrap());
        let off = FirmwareOptions::from_args(&args(&["--legacy-routing"])).unwrap();
        assert!(!off.firmware_routing);
        assert_eq!(
            FirmwareOptions::from_args(&args(&["--firmware-routing", "--legacy-routing"])),
            Ok(off)
        );
        let mut e = Stage4Engine::new(48_000.0);
        assert_eq!(
            e.firmware_routing(),
            FirmwareRouting::Off,
            "raw engine default"
        );
        FirmwareOptions::default().apply_to(&mut e);
        assert_eq!(e.firmware_routing(), FirmwareRouting::On);
        assert_eq!(FirmwareOptions::default().summary(), "defaults");
        assert!(off.summary().contains("legacy-routing"));
        off.apply_exact(&mut e);
        assert_eq!(e.firmware_routing(), FirmwareRouting::Off);
    }

    #[test]
    fn amp_path_and_rotary_drive_parse_apply_and_revert() {
        let o = FirmwareOptions::from_args(&args(&[
            "--amp-path",
            "engine",
            "--rotary-drive",
            "scaled",
        ]))
        .unwrap();
        assert_eq!(
            (o.amp_path, o.rotary_drive),
            (Some(false), RotaryDrive::Scaled)
        );
        assert!(FirmwareOptions::from_args(&args(&["--amp-path", "x"])).is_err());
        assert!(FirmwareOptions::from_args(&args(&["--rotary-drive", "x"])).is_err());
        assert_eq!(parse_rotary_drive("Unity"), Ok(RotaryDrive::Unity));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(!e.fx_chains[2].firmware_fx.amp && e.organ_a.rotary_drive_scaled);
        let s = o.summary();
        assert!(s.contains("amp=engine") && s.contains("rotary=Scaled"));
        let u = FirmwareOptions {
            rotary_drive: RotaryDrive::Unity,
            amp_path: Some(true),
            piano_bus_scale: true,
            ..Default::default()
        };
        u.apply_exact(&mut e);
        assert!(e.fx_chains[2].firmware_fx.amp && e.organ_b.rotary_drive_unity);
        assert!(!e.organ_b.rotary_drive_scaled && e.piano_a.firmware_bus_scale);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.organ_a.rotary_drive_unity && !e.piano_b.firmware_bus_scale);
        assert_eq!(
            e.organ_a.rotary_drive, 0.2,
            "the stored drive is never rewritten"
        );
        assert!(u.summary().contains("piano-bus"));
    }

    #[test]
    fn repeated_apply_exact_keeps_b3_wheels_and_their_phases() {
        let o = FirmwareOptions {
            tone_source: Some(ToneWheelSource::B3Wheels),
            b3_tail: Some(false),
            farfisa_processor: None,
            b3_bass_processor: None,
            b3_bass_exact: None,
            b3_bass_leak: None,
            percussion_b3_only: None,
            b3_percussion_soft_dry: false,
            b3_top_fold: false,
            leslie_rotor_period: false,
            b3_percussion_gain: None,
            b3_percussion_envelope: None,
            b3_processor: None,
            b3_processor_fast: None,
            b3_voice_alloc: None,
            pipe2_wave: None,
            b3_scanner: None,
            b3_scanner_only: None,
            farfisa_vibrato: None,
            pipe_vibrato: None,
            ..Default::default()
        };
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_exact(&mut e);
        e.organ_a.rotary_enabled = false;
        e.organ_a.note_on(60);
        let first: Vec<f32> = (0..2_000).map(|_| e.organ_a.render_frame()[0]).collect();
        o.apply_exact(&mut e); // same options again while playing: no table rebuild, no phase reset
        let mut fresh = Stage4Engine::new(48_000.0);
        o.apply_exact(&mut fresh);
        fresh.organ_a.rotary_enabled = false;
        fresh.organ_a.note_on(60);
        let again: Vec<f32> = (0..4_000)
            .map(|_| fresh.organ_a.render_frame()[0])
            .collect();
        let cont: Vec<f32> = (0..2_000).map(|_| e.organ_a.render_frame()[0]).collect();
        assert_eq!(first, again[..2_000]);
        assert_eq!(cont, again[2_000..]);
    }

    #[test]
    fn the_252_tick_rotor_is_the_default_and_legacy_opts_out() {
        assert!(FirmwareOptions::default().leslie_rotor_period);
        assert!(!FirmwareOptions::legacy_all().leslie_rotor_period);
        let off = from_args_no_env(&args(&["--legacy-leslie-rotor-period"])).unwrap();
        assert!(off.summary().contains("legacy-leslie-rotor-period"));
        let mut e = Stage4Engine::new(48_000.0);
        off.apply_to(&mut e);
        assert!(e.leslie_units().iter().all(|(o, _)| o.legacy_rotor_period));
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(e.leslie_units().iter().all(|(o, _)| !o.legacy_rotor_period));
    }

    #[test]
    fn summary_lists_active_paths() {
        assert_eq!(FirmwareOptions::default().summary(), "defaults");
        let s = FirmwareOptions::firmware_all().summary();
        assert!(s.contains("tone=Firmware") && !s.contains("legacy-piano"));
        let shaped = FirmwareOptions {
            synth_shape_milli: Some(250),
            ..Default::default()
        };
        assert!(shaped.summary().contains("shape=0.25"));
        assert!(FirmwareOptions::legacy_all()
            .summary()
            .contains("legacy-piano"));
    }

    #[test]
    fn apply_exact_sets_and_clears_the_b3_percussion_switches() {
        // the standalone applies options through `apply_exact` (`SetFirmwareOptions`)
        let mut e = Stage4Engine::new(48_000.0);
        let on = FirmwareOptions {
            b3_percussion_gain: Some(true),
            b3_percussion_envelope: Some(true),
            ..FirmwareOptions::default()
        };
        on.apply_exact(&mut e);
        for organ in [&e.organ_a, &e.organ_b] {
            assert!(organ.percussion_fw_gain_on() && organ.percussion_fw_env_on());
        }
        FirmwareOptions::legacy_all().apply_exact(&mut e);
        for organ in [&e.organ_a, &e.organ_b] {
            assert!(!organ.percussion_fw_gain_on() && !organ.percussion_fw_env_on());
        }
    }

    #[test]
    fn b3_percussion_envelope_switch_parses_applies_and_describes() {
        let o = FirmwareOptions::from_args(&args(&["--b3-percussion-envelope", "on"])).unwrap();
        assert_eq!(o.b3_percussion_envelope, Some(true));
        assert!(
            !o.summary().contains("b3-percussion-envelope"),
            "the default"
        );
        let off = FirmwareOptions::from_args(&args(&["--b3-percussion-envelope", "off"])).unwrap();
        assert!(off.summary().contains("b3-percussion-envelope=off"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.organ_a.percussion_fw_env_on());
        apply_b3_percussion_envelope(&mut e, Some(false));
        apply_b3_percussion_envelope(&mut e, o.b3_percussion_envelope);
        assert!(e.organ_a.percussion_fw_env_on() && e.organ_b.percussion_fw_env_on());
        apply_b3_percussion_envelope(&mut e, Some(false));
        assert!(!e.organ_a.percussion_fw_env_on() && !e.organ_b.percussion_fw_env_on());
        assert!(FirmwareOptions::from_args(&args(&["--b3-percussion-envelope", "maybe"])).is_err());
    }

    #[test]
    fn b3_percussion_gain_switch_parses_applies_and_describes() {
        let o = FirmwareOptions::from_args(&args(&["--b3-percussion-gain", "on"])).unwrap();
        assert_eq!(o.b3_percussion_gain, Some(true));
        assert!(!o.summary().contains("b3-percussion-gain"), "the default");
        let off = FirmwareOptions::from_args(&args(&["--b3-percussion-gain", "off"])).unwrap();
        assert!(off.summary().contains("b3-percussion-gain=off"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.organ_a.percussion_fw_gain_on());
        apply_b3_percussion_gain(&mut e, Some(false));
        apply_b3_percussion_gain(&mut e, o.b3_percussion_gain);
        assert!(e.organ_a.percussion_fw_gain_on() && e.organ_b.percussion_fw_gain_on());
        apply_b3_percussion_gain(&mut e, None);
        assert!(
            e.organ_a.percussion_fw_gain_on(),
            "None leaves the engine untouched"
        );
        apply_b3_percussion_gain(&mut e, Some(false));
        assert!(!e.organ_a.percussion_fw_gain_on() && !e.organ_b.percussion_fw_gain_on());
        assert!(FirmwareOptions::from_args(&args(&["--b3-percussion-gain", "maybe"])).is_err());
    }

    #[test]
    fn b3_processor_switch_parses_applies_and_describes() {
        let o = FirmwareOptions::from_args(&args(&["--b3-processor", "on"])).unwrap();
        assert_eq!(o.b3_processor, Some(true));
        assert!(o.summary().contains("b3-processor=on"));
        let mut e = Stage4Engine::new(48_000.0);
        apply_b3_processor(&mut e, Some(true));
        assert!(e.organ_a.b3_processor_on() && e.organ_b.b3_processor_on());
        apply_b3_processor(&mut e, None);
        assert!(e.organ_a.b3_processor_on(), "None leaves it untouched");
        apply_b3_processor(&mut e, Some(false));
        assert!(!e.organ_a.b3_processor_on() && !e.organ_b.b3_processor_on());
        assert!(FirmwareOptions::from_args(&args(&["--b3-processor", "maybe"])).is_err());
        let o = FirmwareOptions::from_args(&args(&["--b3-processor-fast", "on"])).unwrap();
        assert_eq!((o.b3_processor_fast, o.b3_processor), (Some(true), None));
        assert!(o.summary().contains("b3-processor-fast=on"));
        apply_b3_processor_fast(&mut e, o.b3_processor_fast);
        assert!(e.organ_a.b3_processor_fast_on() && e.organ_b.b3_processor_fast_on());
        apply_b3_processor_fast(&mut e, None);
        assert!(e.organ_a.b3_processor_fast_on(), "None leaves it untouched");
        assert!(FirmwareOptions::from_args(&args(&["--b3-processor-fast", "maybe"])).is_err());
        let o = FirmwareOptions::from_args(&args(&["--b3-scanner", "on"])).unwrap();
        assert!(o.b3_scanner == Some(true) && o.summary().contains("b3-scanner=on"));
        apply_b3_scanner(&mut e, o.b3_scanner);
        apply_b3_scanner(&mut e, None);
        assert!(e.organ_a.b3_scanner_on() && e.organ_b.b3_scanner_on());
        assert!(FirmwareOptions::from_args(&args(&["--b3-scanner", "maybe"])).is_err());
    }

    #[test]
    fn b3_bass_processor_switch_parses_applies_and_describes() {
        let o = FirmwareOptions::from_args(&args(&["--b3-bass-processor", "on"])).unwrap();
        assert_eq!(o.b3_bass_processor, Some(true));
        assert!(o.summary().contains("b3-bass-processor=on"));
        let render = |on: Option<bool>| {
            let mut e = Stage4Engine::new(48_000.0);
            apply_b3_bass_processor(&mut e, on);
            e.organ_a.b3_bass_mode = true;
            e.organ_a.tonewheel_source = crate::organ::ToneWheelSource::B3Wheels;
            e.organ_a.rotary_enabled = false;
            e.organ_a.note_on(48);
            (0..6_000)
                .map(|_| e.organ_a.render_frame()[0])
                .collect::<Vec<f32>>()
        };
        let (off, on) = (render(None), render(Some(true)));
        assert!(on.iter().all(|v| v.is_finite()) && on.iter().any(|v| v.abs() > 1e-5));
        // without an OS update file the stage is not built and the layer plays the stage-off model
        let loaded = matches!(crate::organ::b3_bass_firmware_status(), Ok(true));
        assert_eq!(off != on, loaded);
        assert_eq!(o.summary().contains("stage off"), !loaded);
        assert!(
            !FirmwareOptions::from_args(&args(&["--b3-bass-processor", "off"]))
                .unwrap()
                .summary()
                .contains("stage off")
        );
        assert!(parse_on_off("--b3-bass-processor", "x").is_err());
    }

    #[test]
    fn farfisa_processor_switch_parses_applies_and_describes() {
        let o = FirmwareOptions::from_args(&args(&["--farfisa-processor", "on"])).unwrap();
        assert_eq!(o.farfisa_processor, Some(true));
        assert!(o.summary().contains("farfisa-processor=on"));
        // without an OS update file the summary says which model plays (D22, D128)
        let loaded = matches!(crate::organ::farfisa_firmware_status(), Ok(true));
        assert_eq!(o.summary().contains("non-firmware Farfisa model"), !loaded);
        assert!(
            !FirmwareOptions::from_args(&args(&["--farfisa-processor", "off"]))
                .unwrap()
                .summary()
                .contains("non-firmware")
        );
        let mut e = Stage4Engine::new(48_000.0);
        apply_farfisa_processor(&mut e, None);
        assert!(!e.organ_a.farfisa_processor);
        apply_farfisa_processor(&mut e, Some(true));
        assert!(e.organ_a.farfisa_processor && e.organ_b.farfisa_processor);
        assert!(parse_on_off("--farfisa-processor", "x").is_err());
    }

    #[test]
    fn b3_tail_switch_parses_and_changes_the_b3_wheels_render() {
        assert_eq!(parse_on_off("--b3-tail", "Off"), Ok(false));
        assert_eq!(parse_on_off("--b3-tail", "on"), Ok(true));
        assert!(parse_on_off("--b3-tail", "x").is_err());
        let render = |tail: Option<bool>| {
            let mut e = Stage4Engine::new(48_000.0);
            apply_firmware_options(&mut e, Some(ToneWheelSource::B3Wheels), None, false);
            apply_b3_tail(&mut e, tail);
            e.organ_a.note_on(60);
            e.organ_a.rotary_enabled = false;
            (0..4_000)
                .map(|_| e.organ_a.render_frame()[0])
                .collect::<Vec<f32>>()
        };
        let (on, off) = (render(None), render(Some(false)));
        assert_eq!(on, render(Some(true)));
        assert!(on.iter().zip(&off).any(|(a, b)| (a - b).abs() > 1e-4));
    }

    #[test]
    fn parses_values_and_rejects_unknown() {
        assert_eq!(parse_tone_source("Vox"), Ok(ToneWheelSource::Vox));
        assert_eq!(parse_tone_source("b3wheels"), Ok(ToneWheelSource::B3Wheels));
        assert_eq!(parse_tone_source("pipe"), Ok(ToneWheelSource::Firmware));
        assert_eq!(
            parse_tone_source("farfisa"),
            Ok(ToneWheelSource::FarfisaWheels)
        );
        assert!(parse_tone_source("x").is_err());
        assert_eq!(parse_filter_engine("firmware"), Ok(FilterEngine::Firmware));
        assert!(parse_filter_engine("x").is_err());
    }

    #[test]
    fn synth_chain_parses_and_applies_to_every_layer() {
        assert_eq!(parse_synth_chain("strip"), Ok(SynthChain::FirmwareStrip));
        assert_eq!(parse_synth_chain("Legacy"), Ok(SynthChain::Legacy));
        assert!(parse_synth_chain("x").is_err());
        let mut e = Stage4Engine::new(48_000.0);
        assert_eq!(
            e.synth_b.chain,
            SynthChain::FirmwareStrip,
            "the D22 default"
        );
        apply_synth_chain(&mut e, None);
        assert_eq!(
            e.synth_b.chain,
            SynthChain::FirmwareStrip,
            "None leaves the engine default"
        );
        apply_synth_chain(&mut e, Some(SynthChain::Legacy));
        assert_eq!(e.synth_b.chain, SynthChain::Legacy);
        apply_synth_chain(&mut e, Some(SynthChain::FirmwareStrip));
        assert!(e.synth_a.strip_chain() && e.synth_b.strip_chain() && e.synth_c.strip_chain());
    }

    #[test]
    fn piano_level_switch_reaches_both_layers() {
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.piano_a.firmware_velocity_level && e.piano_b.firmware_velocity_level);
        apply_piano_level(&mut e, false);
        assert!(!e.piano_a.firmware_velocity_level && !e.piano_b.firmware_velocity_level);
        apply_piano_level(&mut e, true);
        assert!(e.piano_a.firmware_velocity_level && e.piano_b.firmware_velocity_level);
    }

    #[test]
    fn apply_sets_all_layers_and_none_is_noop() {
        let mut e = Stage4Engine::new(48_000.0);
        apply_firmware_options(&mut e, None, None, false);
        assert_eq!(e.organ_a.tonewheel_source, ToneWheelSource::ModelDefault);
        assert_eq!(e.synth_c.filter_engine, FilterEngine::Zdf);
        assert_eq!(e.fx_chains[0].firmware_fx, FirmwareFx::DEFAULT);
        apply_firmware_options(
            &mut e,
            Some(ToneWheelSource::Vox),
            Some(FilterEngine::Firmware),
            true,
        );
        assert_eq!(e.organ_b.tonewheel_source, ToneWheelSource::Vox);
        assert_eq!(e.synth_b.filter_engine, FilterEngine::Firmware);
        assert_eq!(e.fx_chains[6].firmware_fx, FirmwareFx::ALL);
    }

    #[test]
    fn legacy_vox_is_the_opt_out_of_the_vox_firmware_default() {
        let d = FirmwareOptions::default();
        assert!(!d.legacy_vox && !FirmwareOptions::firmware_all().legacy_vox);
        assert!(FirmwareOptions::legacy_all().legacy_vox);
        let o = FirmwareOptions::from_args(&args(&["--legacy-vox"])).unwrap();
        assert!(o.legacy_vox && o.summary().contains("legacy-vox"));
        assert!(!d.summary().contains("legacy-vox"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.organ_a.legacy_vox && e.organ_b.legacy_vox);
        d.apply_to(&mut e);
        assert!(!e.organ_a.legacy_vox && !e.organ_b.legacy_vox);
    }

    #[test]
    fn legacy_b3_is_the_opt_out_of_the_b3_wheels_default() {
        let d = FirmwareOptions::default();
        assert!(!d.legacy_b3 && !FirmwareOptions::firmware_all().legacy_b3);
        assert!(FirmwareOptions::legacy_all().legacy_b3);
        let o = FirmwareOptions::from_args(&args(&["--legacy-b3"])).unwrap();
        assert!(o.legacy_b3 && o.summary().contains("legacy-b3"));
        assert!(!d.summary().contains("legacy-b3"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.organ_a.legacy_b3 && e.organ_b.legacy_b3);
        assert_eq!(e.organ_a.effective_tone_source(), ToneWheelSource::Legacy);
        d.apply_to(&mut e);
        assert!(!e.organ_a.legacy_b3 && !e.organ_b.legacy_b3);
        // D225: the engine default organ is the B3 generator at the firmware level law
        assert_eq!(e.organ_a.effective_tone_source(), ToneWheelSource::B3Wheels);
    }

    #[test]
    fn the_midi_controllers_are_on_by_default_and_the_opt_out_reaches_the_engine() {
        let d = FirmwareOptions::default();
        assert!(d.midi_cc && FirmwareOptions::firmware_all().midi_cc);
        assert!(!FirmwareOptions::legacy_all().midi_cc);
        let o = from_args_no_env(&args(&["--legacy-midi-cc"])).unwrap();
        assert!(!o.midi_cc && o.summary().contains("legacy-midi-cc"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(!e.firmware_midi_cc);
        d.apply_to(&mut e);
        assert!(e.firmware_midi_cc);
    }

    #[test]
    fn the_master_volume_smoother_is_on_by_default_and_the_opt_out_reaches_the_engine() {
        let d = FirmwareOptions::default();
        assert!(d.master_volume_smooth && FirmwareOptions::firmware_all().master_volume_smooth);
        assert!(!FirmwareOptions::legacy_all().master_volume_smooth);
        let o = from_args_no_env(&args(&["--legacy-master-volume-step"])).unwrap();
        assert!(!o.master_volume_smooth);
        assert!(o.summary().contains("legacy-master-volume-step"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(!e.master_volume_smooth());
        d.apply_to(&mut e);
        assert!(e.master_volume_smooth());
    }

    #[test]
    fn compressor_response_is_on_by_default_and_the_opt_out_parses() {
        let d = FirmwareOptions::default();
        assert!(d.fx.compressor_response && FirmwareOptions::firmware_all().fx.compressor_response);
        assert!(!FirmwareOptions::legacy_all().fx.compressor_response);
        let o = FirmwareOptions::from_args(&args(&["--legacy-compressor-response"])).unwrap();
        assert!(!o.fx.compressor_response);
        assert!(o.summary().contains("legacy-compressor-response"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e
            .fx_chains
            .iter()
            .all(|c| !c.firmware_fx.compressor_response));
    }

    #[test]
    fn pump_clock_law_is_the_default_and_the_opt_out_reaches_fx_chains() {
        let d = FirmwareOptions::default();
        assert!(d.fx.pump_clock_law && FirmwareOptions::firmware_all().fx.pump_clock_law);
        assert!(!d.summary().contains("pump-clock-law"));

        let o = FirmwareOptions::from_args(&args(&["--legacy-pump-clock-law"])).unwrap();
        assert!(!o.fx.pump_clock_law && o.summary().contains("legacy-pump-clock-law"));
        assert!(!o.fx.pump_clock_kbd_restart && !d.fx.pump_clock_kbd_restart);
        let k = FirmwareOptions::from_args(&args(&["--pump-clock-kbd-restart"])).unwrap();
        assert!(k.fx.pump_clock_kbd_restart && k.summary().contains("pump-clock-kbd-restart"));

        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.fx_chains.iter().all(|c| !c.firmware_fx.pump_clock_law));
        d.apply_to(&mut e);
        assert!(e.fx_chains.iter().all(|c| c.firmware_fx.pump_clock_law));
        assert!(e
            .fx_chains
            .iter()
            .all(|c| !c.firmware_fx.pump_clock_kbd_restart));
        k.apply_to(&mut e);
        assert!(e
            .fx_chains
            .iter()
            .all(|c| c.firmware_fx.pump_clock_kbd_restart));
    }

    #[test]
    fn delay_loop_latency_units_is_on_by_default_and_legacy_opts_out() {
        let d = FirmwareOptions::default();
        assert!(d.fx.delay_loop_latency_units && d.fx.delay_loop_latency);
        assert!(!d.summary().contains("delay-loop-latency-units"));
        let o = FirmwareOptions::from_args(&args(&["--legacy-delay-loop-latency-units"])).unwrap();
        assert!(!o.fx.delay_loop_latency_units && o.fx.delay_loop_latency);
        assert!(o.summary().contains("legacy-delay-loop-latency-units"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e
            .fx_chains
            .iter()
            .all(|c| !c.firmware_fx.delay_loop_latency_units));
        let back =
            FirmwareOptions::from_args(&args(&["--legacy-all", "--fx-delay-loop-latency-units"]))
                .unwrap();
        assert!(back.fx.delay_loop_latency_units);
    }

    #[test]
    fn delay_loop_latency_parses_summarizes_and_applies_to_fx_chains() {
        let d = FirmwareOptions::default();
        assert!(d.fx.delay_loop_latency && !d.summary().contains("delay-loop-latency"));
        let o = FirmwareOptions::from_args(&args(&["--legacy-delay-loop-latency"])).unwrap();
        assert!(!o.fx.delay_loop_latency && o.summary().contains("legacy-delay-loop-latency"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e
            .fx_chains
            .iter()
            .all(|c| !c.firmware_fx.delay_loop_latency));
    }

    #[test]
    fn the_40_bit_chorus_is_the_default_and_the_legacy_flag_opts_out() {
        let d = FirmwareOptions::default();
        assert!(d.fx.chorus_ext40 && FirmwareOptions::firmware_all().fx.chorus_ext40);
        assert!(!d.summary().contains("chorus-ext40"));

        let o = FirmwareOptions::from_args(&args(&["--legacy-chorus-ext40"])).unwrap();
        assert!(!o.fx.chorus_ext40 && o.summary().contains("legacy-chorus-ext40"));
        let kept = FirmwareOptions::from_args(&args(&["--chorus-ext40"])).unwrap();
        assert!(kept.fx.chorus_ext40);

        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.fx_chains.iter().all(|c| c.firmware_fx.chorus_ext40));
        o.apply_to(&mut e);
        assert!(e.fx_chains.iter().all(|c| !c.firmware_fx.chorus_ext40));
        d.apply_to(&mut e);
        assert!(e.fx_chains.iter().all(|c| c.firmware_fx.chorus_ext40));
    }

    #[test]
    fn mod_fx_laws_are_the_default_and_the_legacy_flag_opts_out() {
        // D380: the verified Mod 1 / Mod 2 laws are the default (opt-in in D314).
        let d = FirmwareOptions::default();
        assert!(d.fx.mod_fx_laws && FirmwareOptions::firmware_all().fx.mod_fx_laws);
        assert!(!d.summary().contains("mod-fx-laws"), "{}", d.summary());
        assert!(!FirmwareOptions::legacy_all().fx.mod_fx_laws);

        let o = FirmwareOptions::from_args(&args(&["--legacy-mod-fx-laws"])).unwrap();
        assert!(!o.fx.mod_fx_laws && o.fx.mod2 && o.fx.mod1);
        assert!(
            o.summary().contains("legacy-mod-fx-laws"),
            "{}",
            o.summary()
        );
        // the opt-out also wins over the firmware preset, the old opt-in spelling stays accepted
        let f =
            FirmwareOptions::from_args(&args(&["--firmware-all", "--legacy-mod-fx-laws"])).unwrap();
        assert!(!f.fx.mod_fx_laws);
        let l = FirmwareOptions::from_args(&args(&["--legacy-all", "--mod-fx-laws"])).unwrap();
        assert!(l.fx.mod_fx_laws);
        // `--legacy-fx-ports` already restores the pre-D314 coefficients and names itself only
        let p = FirmwareOptions::from_args(&args(&["--legacy-fx-ports"])).unwrap();
        assert!(!p.fx.mod_fx_laws && !p.summary().contains("legacy-mod-fx-laws"));

        let combined =
            FirmwareOptions::from_args(&args(&["--firmware-fx-ports", "parity"])).unwrap();
        assert!(combined.fx.mod_fx_laws && combined.fx.mod2 && combined.fx.reverb);

        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.fx_chains.iter().all(|c| !c.firmware_fx.mod_fx_laws));

        d.apply_to(&mut e);
        assert!(e.fx_chains.iter().all(|c| c.firmware_fx.mod_fx_laws));
    }

    #[test]
    fn piano_type_gating_is_opt_in_and_reaches_both_layers() {
        assert!(!FirmwareOptions::firmware_all().piano_type_gating);
        let on = FirmwareOptions::from_args(&args(&["--piano-type-gating"])).unwrap();
        assert!(on.summary().contains("piano-type-gating"));
        let mut engine = Stage4Engine::new(48_000.0);
        assert!(!engine.piano_a.type_gating);
        on.apply_to(&mut engine);
        assert!(engine.piano_a.type_gating && engine.piano_b.type_gating);
    }

    #[test]
    fn piano_unison_is_opt_in_and_reaches_both_layers() {
        let off = FirmwareOptions::from_args(&args(&[])).unwrap();
        assert!(!off.piano_unison && !off.summary().contains("piano-unison"));
        assert!(!FirmwareOptions::firmware_all().piano_unison);
        let on = FirmwareOptions::from_args(&args(&["--piano-unison-fw"])).unwrap();
        assert!(on.summary().contains("piano-unison"));
        let mut engine = Stage4Engine::new(48_000.0);
        on.apply_to(&mut engine);
        assert!(engine.piano_a.firmware_unison && engine.piano_b.firmware_unison);
    }

    #[test]
    fn the_ladder_oversample_is_opt_in_and_reaches_every_layer() {
        assert!(!FirmwareOptions::default().synth_ladder_oversample);
        assert!(!FirmwareOptions::firmware_all().synth_ladder_oversample);
        assert!(!FirmwareOptions::legacy_all().synth_ladder_oversample);
        let on = FirmwareOptions::from_args(&["--synth-ladder-oversample".into()]).unwrap();
        assert!(on.synth_ladder_oversample);
        assert!(on.summary().contains("ladder-oversample"));
        let mut e = Stage4Engine::new(44_100.0);
        assert!(!e.synth_a.fw_ladder_oversample);
        on.apply_to(&mut e);
        assert!(e.synth_a.fw_ladder_oversample && e.synth_b.fw_ladder_oversample);
        assert!(e.synth_c.fw_ladder_oversample);
    }
}

#[cfg(test)]
#[path = "render_opts_ports_tests.rs"]
mod ports_tests;
