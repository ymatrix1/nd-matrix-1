//! Native side of the full-sound census against the LLE (`tools/lle_full_census.py`): what of a
//! factory program the oracle has to bind, the wet / dry variants and the event list on the
//! ARM-tick time axis. Offline tooling only.

use nord_core::cbin::{FxDecoded, ProgramDecoded, ProgramSoundRefs};
use nord_core::engine::{FirmwareRouting, Stage4Engine};
use nord_core::synth::SynthOscMode;

mod ablate;
mod amp_vary;
mod dry;
mod events;
mod oracle_limits;
mod organ_only;
mod same_input;
pub use ablate::{ablated_program_bytes, synth_summary, ABLATIONS};
pub use amp_vary::{amp_variant_bytes, saw_layer_a_bytes, AMP_VARIANTS};
pub use dry::{dry_program_bytes, only_effects_bytes, EFFECT_KINDS};
pub use events::parse_event;
pub use oracle_limits::oracle_limits;
pub use organ_only::{
    mute_all_but_organ, organ_only_bytes, organ_only_routing, organ_only_slug, organ_summary,
};
pub use same_input::{fx_with, single_source, transfer, FX_SWITCHES};

/// ASSUMED: frame rate of the LLE host buffer (`nord_sharc::audio_clock::FRAME_RATE_HZ`,
/// checked by the test `the_rate_is_the_lle_host_rate`), so both sides share a time axis.
pub const RATE: f64 = 43_402.343_75;
/// VERIFIED: ARM timer ticks per second of the LLE run (`lle_engine_run --ticks`); checked by
/// `tests::the_tick_rate_is_the_lle_timer_rate` (the firmware stores behind it:
/// `the_firmware_declares_a_24_mhz_auxclk_and_divides_it_by_1000`).
pub const TICKS_PER_SECOND: f64 = 24_000.0;

/// Host frame of ARM tick `tick`.
pub fn frame_of_tick(tick: u64) -> usize {
    (tick as f64 / TICKS_PER_SECOND * RATE).round() as usize
}

/// Every effect block of a program: organ, piano A and B, synth A, B and C.
fn blocks(p: &mut ProgramDecoded) -> [&mut FxDecoded; 6] {
    [
        &mut p.organ.fx,
        &mut p.piano.fx_a,
        &mut p.piano.fx_b,
        &mut p.synth.fx_a,
        &mut p.synth.fx_b,
        &mut p.synth.fx_c,
    ]
}

const BLOCK_NAMES: [&str; 6] = ["org", "pno1", "pno2", "syn1", "syn2", "syn3"];

/// Clears every per-layer effect and the master compressor, for the dry variant.
pub fn make_dry(p: &mut ProgramDecoded) {
    for f in blocks(p) {
        f.mod1_enabled = false;
        f.mod2_enabled = false;
        f.amp_enabled = false;
        f.comp_enabled = false;
        f.delay_enabled = false;
        f.reverb_enabled = false;
    }
    p.global.master_compressor = 0.0;
}

/// The layers that sound when the program loads: bits 0 and 1 organ A and B, 2 and 3 piano A and
/// B, 4 to 6 synth A to C (scene I). The layer flags of a section that is switched off do not
/// count. Read with [`FirmwareRouting::On`], which the renders use by default
/// (`FirmwareOptions::default`) and the oracle follows: a bare engine falls back to other layers
/// when the scene mask is empty.
pub fn sounding_mask(p: &ProgramDecoded) -> u8 {
    let mut engine = Stage4Engine::new(48_000.0);
    engine.apply_program(p);
    engine.set_firmware_routing(FirmwareRouting::On);
    engine.scene.scene_1_mask
}

/// Whether the layer behind effect block `i` of [`blocks`] sounds under `mask`.
fn layer_on(mask: u8, i: usize) -> bool {
    let bits = [0b11, 1 << 2, 1 << 3, 1 << 4, 1 << 5, 1 << 6];
    mask & bits[i] != 0
}

/// The synth layers of `p` that sound under `mask`, each with its reference.
fn synth_on<T>(p: &ProgramDecoded, refs: [T; 3], mask: u8) -> Vec<(SynthOscMode, T)> {
    [&p.synth.layer_a, &p.synth.layer_b, &p.synth.layer_c]
        .into_iter()
        .zip(refs)
        .enumerate()
        .filter(|(i, _)| layer_on(mask, 3 + i))
        .map(|(_, (l, r))| (l.osc_mode, r))
        .collect()
}

/// The effects that are on in the blocks of enabled layers, e.g. `org:amp,rvb syn1:dly`.
pub fn fx_summary(p: &mut ProgramDecoded) -> String {
    let mask = sounding_mask(p);
    let mut out = Vec::new();
    for (i, f) in blocks(p).into_iter().enumerate() {
        if !layer_on(mask, i) {
            continue;
        }
        let on: Vec<&str> = [
            ("mod1", f.mod1_enabled),
            ("mod2", f.mod2_enabled),
            ("amp", f.amp_enabled),
            ("comp", f.comp_enabled),
            ("dly", f.delay_enabled),
            ("rvb", f.reverb_enabled),
        ]
        .iter()
        .filter_map(|(n, on)| on.then_some(*n))
        .collect();
        if !on.is_empty() {
            out.push(format!("{}:{}", BLOCK_NAMES[i], on.join(",")));
        }
    }
    out.join(" ")
}

/// Engines of the sounding layers, in the order `organ`, `piano`, `synth`, `sample` (a synth
/// layer in SAMPLE mode counts as `sample`).
pub fn engines(p: &ProgramDecoded) -> Vec<&'static str> {
    let mask = sounding_mask(p);
    let synth = synth_on(p, [(), (), ()], mask);
    let sampled = |s: bool| synth.iter().any(|l| (l.0 == SynthOscMode::Sample) == s);
    [
        ("organ", layer_on(mask, 0)),
        ("piano", layer_on(mask, 1) || layer_on(mask, 2)),
        ("synth", sampled(false)),
        ("sample", sampled(true)),
    ]
    .into_iter()
    .filter_map(|(n, on)| on.then_some(n))
    .collect()
}

/// Piano bit of `section_enable_i` / `_ii` (organ is `0b100`, synth `0b001`).
/// ASSUMED: `nord_core::engine::routing::default_layer_a`, checked by
/// `engines_and_a_muted_piano`.
const PIANO_SECTION: u8 = 0b010;

/// Switches both piano layers off (the native side of a mixed program the oracle plays without
/// its piano).
pub fn mute_piano(p: &mut ProgramDecoded) {
    p.piano.layer_a.enabled = false;
    p.piano.layer_b.enabled = false;
    p.global.scene_1_mask &= !0b1100;
    p.global.scene_2_mask &= !0b1100;
    // an enabled section with no layer bit plays layer A (`default_layer_a`): switch it off too
    p.global.section_enable_i &= !PIANO_SECTION;
    p.global.section_enable_ii &= !PIANO_SECTION;
}

/// Reverb type to hand the oracle (`lle_engine_run --fx-reverb`): the first enabled layer with
/// reverb on, in the order synth, piano, organ. VERIFIED: `FxDecoded::reverb_type4` is the `kRvbType` value `0..=11`
/// (`docs/research/fx-reverb-names.md`, `tools/fx_reverb_names.py`), not the 3-bit model field `reverb_type_raw`. ASSUMED: one
/// type stands for the program (the oracle edits all its FX core 1 units at once).
pub fn oracle_reverb_type(p: &mut ProgramDecoded) -> Option<u8> {
    let mask = sounding_mask(p);
    let all = blocks(p);
    [3, 4, 5, 1, 2, 0]
        .into_iter()
        .find(|&i| layer_on(mask, i) && all[i].reverb_enabled)
        .map(|i| all[i].reverb_type4())
}

/// The sounds the oracle binds for a program: a sample per synth layer and one piano (its
/// harness takes one), and whether the program asks for more than that.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct OracleSounds {
    /// The sample of the first sounding SAMPLE layer, which the other layers take by default.
    pub sample: Option<String>,
    /// `(layer a, b or c, sample)` of the sounding SAMPLE layers with another multisample
    /// (`lle_engine_run --sample-layer`).
    pub layer_samples: Vec<(char, String)>,
    /// Sounding SAMPLE layers whose sample id names no file of the backup: the oracle gives them
    /// `sample`, another layer's file, if there is one (`ns4-lcsm`).
    pub sample_stand_in: Vec<char>,
    pub piano: Option<String>,
    /// Piano layer of `piano`: `A` or `B`.
    pub piano_layer: char,
    /// Both piano layers are on.
    pub piano_one_of_two: bool,
    /// The piano of layer B when both layers are on and name a file (layer A is then `piano`).
    pub piano_second: Option<String>,
}

/// [`OracleSounds`] of a program whose references are `refs`.
pub fn oracle_sounds(p: &ProgramDecoded, refs: &ProgramSoundRefs) -> OracleSounds {
    let mask = sounding_mask(p);
    let layers = [
        ('a', &p.synth.layer_a, &refs.synth_a),
        ('b', &p.synth.layer_b, &refs.synth_b),
        ('c', &p.synth.layer_c, &refs.synth_c),
    ];
    let sampled: Vec<(char, Option<&String>)> = (3..)
        .zip(layers)
        .filter(|(i, (_, l, _))| layer_on(mask, *i) && l.osc_mode == SynthOscMode::Sample)
        .map(|(_, (name, _, r))| (name, r.as_ref()))
        .collect();
    let samples: Vec<(char, &String)> = sampled
        .iter()
        .filter_map(|&(name, r)| Some((name, r?)))
        .collect();
    let sample_stand_in = sampled
        .iter()
        .filter_map(|&(name, r)| r.is_none().then_some(name))
        .collect();
    let first = samples.first().map(|s| s.1);
    let layer_samples = samples
        .iter()
        .filter(|s| Some(s.1) != first)
        .map(|(name, r)| (*name, (*r).clone()))
        .collect();
    let (on_a, on_b) = (layer_on(mask, 1), layer_on(mask, 2));
    let a = on_a.then(|| refs.piano_a.clone()).flatten();
    let b = on_b.then(|| refs.piano_b.clone()).flatten();
    OracleSounds {
        sample: first.cloned(),
        layer_samples,
        sample_stand_in,
        piano_layer: if a.is_none() && b.is_some() { 'B' } else { 'A' },
        piano_one_of_two: on_a && on_b,
        piano_second: a.as_ref().and(b.clone()),
        piano: a.or(b),
    }
}

/// File-system safe name of a backup entry (`Bank_A__12dB_Sweep`), as `lle_program_census.slug`.
pub fn slug(entry: &str) -> String {
    let p = std::path::Path::new(entry);
    let part = |s: Option<&std::ffi::OsStr>| s.and_then(|s| s.to_str()).unwrap_or("").to_string();
    let raw = format!(
        "{}__{}",
        part(p.parent().and_then(|d| d.file_name())),
        part(p.file_stem())
    );
    let mut out = String::new();
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('_') || c == '_' {
            out.push('_');
        }
    }
    out.trim_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_is_the_lle_host_rate() {
        assert_eq!(RATE, nord_sharc::audio_clock::FRAME_RATE_HZ);
        assert_eq!(frame_of_tick(14_000), 25_318);
    }

    fn program() -> ProgramDecoded {
        let mut p = ProgramDecoded::default();
        p.organ.layer_a_enabled = false;
        p.organ.layer_b_enabled = false;
        p.piano.layer_a.enabled = false;
        p.piano.layer_b.enabled = false;
        p.synth.layer_a.enabled = true;
        p.synth.layer_b.enabled = false;
        p.synth.layer_c.enabled = false;
        for f in blocks(&mut p) {
            f.mod1_enabled = false;
            f.mod2_enabled = false;
            f.amp_enabled = false;
            f.comp_enabled = false;
            f.delay_enabled = false;
            f.reverb_enabled = false;
        }
        p.global.scene_1_mask = 1 << 4;
        p.global.section_enable_i = 0b001; // synth only, as the mask
        p
    }

    #[test]
    fn a_section_that_is_off_does_not_sound() {
        let mut p = program();
        p.organ.layer_a_enabled = true;
        assert_eq!(sounding_mask(&p), 1 << 4);
        assert_eq!(engines(&p), vec!["synth"]);
    }

    #[test]
    fn an_empty_scene_mask_is_read_as_the_firmware_does() {
        let mut p = program();
        p.global.scene_1_mask = 0;
        // layer flags of sections that are off, as in `Burning Lead`
        p.organ.layer_a_enabled = true;
        p.piano.layer_a.enabled = true;
        assert_eq!(sounding_mask(&p), 1 << 4);
        assert_eq!(engines(&p), vec!["synth"]);
    }

    #[test]
    fn dry_switches_every_effect_and_the_master_compressor_off() {
        let mut p = program();
        p.global.master_compressor = 3.0;
        p.synth.fx_a.delay_enabled = true;
        p.synth.fx_a.reverb_enabled = true;
        assert_eq!(fx_summary(&mut p), "syn1:dly,rvb");
        make_dry(&mut p);
        assert_eq!(fx_summary(&mut p), "");
        assert_eq!(p.global.master_compressor, 0.0);
    }

    #[test]
    fn effects_of_a_layer_that_is_off_are_not_counted() {
        let mut p = program();
        p.organ.fx.reverb_enabled = true;
        p.organ.fx.reverb_type_raw = 5;
        p.organ.fx.amp_type_new = 0;
        assert_eq!(fx_summary(&mut p), "");
        assert_eq!(oracle_reverb_type(&mut p), None);
        p.global.scene_1_mask |= 1;
        assert_eq!(
            oracle_reverb_type(&mut p),
            Some(10),
            "model 5, no variation"
        );
        p.synth.fx_a.reverb_enabled = true;
        p.synth.fx_a.reverb_type_raw = 3;
        p.synth.fx_a.amp_type_new = 0x100; // the variation bit
        assert_eq!(
            oracle_reverb_type(&mut p),
            Some(7),
            "kRvbType, not the model"
        );
    }

    #[test]
    fn oracle_sounds_takes_a_sample_per_layer_and_one_piano() {
        let mut p = program();
        p.synth.layer_a.osc_mode = SynthOscMode::Sample;
        p.synth.layer_b.enabled = true;
        p.synth.layer_b.osc_mode = SynthOscMode::Sample;
        p.global.scene_1_mask = 0b0011_1000;
        let refs = ProgramSoundRefs {
            piano_a: Some("a.npno".into()),
            piano_b: Some("b.npno".into()),
            synth_a: Some("x.nsmp4".into()),
            synth_b: Some("y.nsmp4".into()),
            synth_c: None,
        };
        let s = oracle_sounds(&p, &refs);
        assert_eq!(s.sample.as_deref(), Some("x.nsmp4"));
        assert_eq!(s.layer_samples, [('b', "y.nsmp4".to_string())]);
        assert_eq!((s.piano.as_deref(), s.piano_layer), (Some("b.npno"), 'B'));
        assert_eq!(
            (s.piano_second.as_deref(), s.piano_one_of_two),
            (None, false)
        );
        // a layer C that is off takes no sample, and one with the default's sample none of its own
        let both_x = ProgramSoundRefs {
            synth_b: Some("x.nsmp4".into()),
            synth_c: Some("z.nsmp4".into()),
            ..refs.clone()
        };
        assert!(oracle_sounds(&p, &both_x).layer_samples.is_empty());
        p.global.scene_1_mask |= 1 << 2;
        let s = oracle_sounds(&p, &refs);
        assert_eq!((s.piano.as_deref(), s.piano_layer), (Some("a.npno"), 'A'));
        assert_eq!(s.piano_second.as_deref(), Some("b.npno"));
        assert!(s.piano_one_of_two);
        assert!(s.sample_stand_in.is_empty());
        // a sounding layer whose sample the backup lacks is recorded, not silently given another
        let missing = ProgramSoundRefs {
            synth_b: None,
            ..refs
        };
        let s = oracle_sounds(&p, &missing);
        assert_eq!(
            (s.sample.as_deref(), s.sample_stand_in),
            (Some("x.nsmp4"), vec!['b'])
        );
    }

    #[test]
    fn engines_and_a_muted_piano() {
        let mut p = program();
        assert_eq!(engines(&p), vec!["synth"]);
        p.synth.layer_b.osc_mode = SynthOscMode::Sample;
        p.global.scene_1_mask = 0b0011_0110;
        assert_eq!(engines(&p), vec!["organ", "piano", "synth", "sample"]);
        mute_piano(&mut p);
        assert_eq!(engines(&p), vec!["organ", "synth", "sample"]);
        // with the piano section enabled, clearing the layer bits alone would bring layer A back
        let mut p = program();
        p.synth.layer_a.enabled = true;
        p.global.section_enable_i = 0b011;
        p.global.scene_1_mask = 0b0001_0100;
        assert_eq!(engines(&p), vec!["piano", "synth"]);
        mute_piano(&mut p);
        assert_eq!(engines(&p), vec!["synth"]);
    }

    #[test]
    fn slug_matches_the_program_census() {
        assert_eq!(slug("Program/Bank A/12dB Sweep.ns4p"), "Bank_A__12dB_Sweep");
        assert_eq!(slug("Program/Bank E/B3 & Pno.ns4p"), "Bank_E__B3_Pno");
    }

    #[test]
    fn the_tick_rate_is_the_lle_timer_rate() {
        assert_eq!(TICKS_PER_SECOND, nord_lle::tick_budget::TIMER_HZ as f64);
    }
}
