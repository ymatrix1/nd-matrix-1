//! Audit of the stored switches and options of a program: every one is set to its neutral value in
//! the decoded program, both programs are rendered with the same MIDI, and the difference is read
//! against the signal. A switch whose difference stays far under the signal on every program that
//! uses it does nothing a player can hear. Piano sound options are not listed (covered by the
//! string resonance work).

use nord_core::midi::MidiEvent;
use nord_core::render::TimedEvent;
use serde_json::{json, Value};

/// ASSUMED (tool conventions, not hardware facts): a difference this far under the signal is
/// nearly silent, and this far under it is silent.
pub const NEAR_SILENT_DB: f64 = -40.0;
/// ASSUMED: see [`NEAR_SILENT_DB`].
pub const SILENT_DB: f64 = -60.0;

/// When a field counts as used, and the value it is set to for the comparison.
#[derive(Debug, Clone, Copy)]
pub enum Neutral {
    /// `true` becomes `false`.
    Off,
    /// A number other than 0 becomes 0.
    Zero,
    /// A string other than this one becomes it.
    Name(&'static str),
}

/// One field of one block of the program.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    /// Path inside the block, `.` separated.
    pub path: &'static str,
    pub neutral: Neutral,
    /// A `bool` of the same block that must be on, else the field has nothing to act on.
    pub gate: Option<&'static str>,
}

const fn f(path: &'static str, neutral: Neutral, gate: Option<&'static str>) -> Field {
    Field {
        path,
        neutral,
        gate,
    }
}

use Neutral::{Name, Off, Zero};

/// Fields of a synth layer.
pub const SYNTH: &[Field] = &[
    f("amp_velocity", Zero, None),
    f("arp_enabled", Off, None),
    f("arp.kb_sync", Off, Some("arp_enabled")),
    f("arp.mst_clk", Off, Some("arp_enabled")),
    f("arp.zigzag", Off, Some("arp_enabled")),
    f("arp.direction", Zero, Some("arp_enabled")),
    f("arp.mode", Zero, Some("arp_enabled")),
    f("arp.range", Zero, Some("arp_enabled")),
    f("pattern.enabled", Off, None),
    f("detune", Zero, None),
    f("unison", Zero, None),
    f("vibrato_mode", Zero, None),
    f("glide", Zero, None),
    f("legato", Off, None),
    f("mono", Off, None),
    f("voice_priority", Zero, None),
    f("filter_on", Off, None),
    f("filter_drive", Zero, Some("filter_on")),
    f("filter_env_amount", Zero, Some("filter_on")),
    f("filter_resonance", Zero, Some("filter_on")),
    f("filter_velocity", Off, Some("filter_on")),
    f("kb_track", Zero, Some("filter_on")),
    f("lfo_amount", Zero, None),
    f("lfo_dest", Name("Off"), None),
    f("lfo_shape", Name("Triangle"), None),
    f("lfo_mst_clk", Off, None),
    f("osc_env_amount", Zero, None),
    f("osc_env_to_pitch", Off, None),
    f("osc_env_velocity", Off, None),
    f("octave", Zero, None),
    f("pan", Zero, None),
    f("pitch_coarse_semi", Zero, None),
    f("pitch_fine_cents", Zero, None),
    f("raw.smp_dynamic", Zero, None),
];

/// Morph amounts of a synth layer (compared with wheel, pedal and aftertouch at full).
pub const SYNTH_MORPH: &[&str] = &[
    "arp_range_morph",
    "filter_cutoff_morph",
    "filter_env_amount_morph",
    "filter_resonance_morph",
    "level_morph",
    "lfo_amount_morph",
    "lfo_rate_morph",
    "osc_ctrl_morph",
    "osc_env_amount_morph",
];

/// Fields of one effects chain.
pub const FX: &[Field] = &[
    f("amp_enabled", Off, None),
    f("amp_drive", Zero, Some("amp_enabled")),
    f("amp_type_new", Zero, Some("amp_enabled")),
    f("eq_bass_db", Zero, None),
    f("eq_mid_db", Zero, None),
    f("eq_treble_db", Zero, None),
    f("comp_enabled", Off, None),
    f("comp_amount", Zero, Some("comp_enabled")),
    f("comp_fast", Off, Some("comp_enabled")),
    f("delay_enabled", Off, None),
    f("delay_mix", Zero, Some("delay_enabled")),
    f("delay_feedback", Zero, Some("delay_enabled")),
    f("delay_clock_sync", Off, Some("delay_enabled")),
    f("delay_fb_filter", Off, Some("delay_enabled")),
    f("delay_fb_fx_type", Zero, Some("delay_enabled")),
    f("delay_mode", Zero, Some("delay_enabled")),
    f("delay_ping_pong", Off, Some("delay_enabled")),
    f("mod1_enabled", Off, None),
    f("mod1_amount", Zero, Some("mod1_enabled")),
    f("mod1_clock_sync", Off, Some("mod1_enabled")),
    f("mod2_enabled", Off, None),
    f("mod2_amount", Zero, Some("mod2_enabled")),
    f("reverb_enabled", Off, None),
    f("reverb_amount", Zero, Some("reverb_enabled")),
    f("reverb_color", Zero, Some("reverb_enabled")),
];

/// Morph amounts of one effects chain.
pub const FX_MORPH: &[&str] = &[
    "amp_drive_morph",
    "delay_feedback_morph",
    "delay_mix_morph",
    "delay_rate_morph",
    "eq_mid_freq_morph",
    "mod1_amount_morph",
    "mod1_rate_morph",
    "mod2_amount_morph",
    "mod2_rate_morph",
    "reverb_amount_morph",
];

/// Fields of the organ section.
pub const ORGAN: &[Field] = &[
    f("b3_bass_a", Off, None),
    f("b3_bass_b", Off, None),
    f("percussion_on", Off, None),
    f("percussion_on_b", Off, None),
    f("percussion_fast", Off, Some("percussion_on")),
    f("percussion_soft", Off, Some("percussion_on")),
    f("percussion_third", Off, Some("percussion_on")),
    f("vibrato_on", Off, None),
    f("vibrato_on_b", Off, None),
    f("vibrato_type", Zero, Some("vibrato_on")),
    f("rotary_enabled", Off, None),
    f("rotary_drive", Zero, Some("rotary_enabled")),
    f("rotary_speed", Name("Slow"), Some("rotary_enabled")),
    f("layer_a_octave", Zero, None),
    f("layer_b_octave", Zero, None),
];

/// Program wide fields.
pub const GLOBAL: &[Field] = &[
    f("global_fx.compressor", Off, None),
    f("global_fx.delay", Off, None),
    f("global_fx.reverb", Off, None),
    f("master_compressor", Zero, None),
    f("master_clock_kbd_sync", Zero, None),
    f("performance.kb_hold", Off, None),
    f("split_enabled", Off, None),
    f("transpose", Zero, Some("transpose_enabled")),
];

fn get<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(v, |v, k| v.get(k))
}

fn set(v: &mut Value, path: &str, new: Value) {
    if let Some(slot) = path.split('.').try_fold(v, |v, k| v.get_mut(k)) {
        *slot = new;
    }
}

/// The neutral value of `field` in `block`, `None` when the program does not use it.
pub fn neutral_value(block: &Value, field: &Field) -> Option<Value> {
    if let Some(g) = field.gate {
        if get(block, g)?.as_bool() != Some(true) {
            return None;
        }
    }
    let v = get(block, field.path)?;
    match field.neutral {
        Off => (v.as_bool()?).then_some(Value::Bool(false)),
        Zero if v.is_u64() || v.is_i64() => (v.as_i64()? != 0).then(|| json!(0)),
        Zero => (v.as_f64()? != 0.0).then(|| json!(0.0)),
        Name(n) => (v.as_str()? != n).then(|| json!(n)),
    }
}

/// One change to try on a program.
#[derive(Debug, Clone)]
pub struct Case {
    /// The option, without the layer letter.
    pub name: String,
    /// JSON path of the block and of the field inside it.
    pub block: String,
    pub path: String,
    pub new: Value,
    /// Compare with the morph controllers at full.
    pub morph: bool,
}

/// The layer of dispatcher index `bit` (Organ A, B, Piano A, B, Synth A, B, C) is in the scene a
/// loaded program starts in (scene 1; a mask of 0 keeps every layer).
fn in_scene(program: &Value, bit: u8) -> bool {
    let mask = get(program, "global.scene_1_mask")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    mask == 0 || mask & (1 << bit) != 0
}

fn layer_sounds(program: &Value, block: &str, bit: u8) -> bool {
    in_scene(program, bit)
        && get(program, &format!("{block}.enabled")).and_then(Value::as_bool) == Some(true)
        && get(program, &format!("{block}.level")).and_then(Value::as_f64) != Some(0.0)
}

fn block_cases(out: &mut Vec<Case>, program: &Value, group: &str, block: &str, fields: &[Field]) {
    let Some(b) = get(program, block) else { return };
    for field in fields {
        if let Some(new) = neutral_value(b, field) {
            out.push(Case {
                name: format!("{group}.{}", field.path),
                block: block.into(),
                path: field.path.into(),
                new,
                // the vibrato modes other than the delayed one wait for wheel or aftertouch
                morph: field.path == "vibrato_mode",
            });
        }
    }
}

fn morph_cases(out: &mut Vec<Case>, program: &Value, group: &str, block: &str, morphs: &[&str]) {
    let Some(b) = get(program, block) else { return };
    for m in morphs {
        let zero = json!({ "wheel": 0.0, "ctrl_pedal": 0.0, "aftertouch": 0.0 });
        let used = ["wheel", "ctrl_pedal", "aftertouch"].iter().any(|s| {
            get(b, &format!("{m}.{s}"))
                .and_then(Value::as_f64)
                .is_some_and(|x| x != 0.0)
        });
        if used {
            out.push(Case {
                name: format!("{group}.{m}"),
                block: block.into(),
                path: (*m).into(),
                new: zero,
                morph: true,
            });
        }
    }
}

/// Every change that applies to the program (its JSON form).
pub fn cases(program: &Value) -> Vec<Case> {
    let mut out = Vec::new();
    block_cases(&mut out, program, "global", "global", GLOBAL);
    let organ_sounds = [("a", 0), ("b", 1)].iter().any(|&(l, bit)| {
        in_scene(program, bit)
            && get(program, &format!("organ.layer_{l}_enabled")).and_then(Value::as_bool)
                == Some(true)
            && get(program, &format!("organ.layer_{l}_level")).and_then(Value::as_f64) != Some(0.0)
    });
    if organ_sounds {
        block_cases(&mut out, program, "organ", "organ", ORGAN);
        block_cases(&mut out, program, "organ.fx", "organ.fx", FX);
        morph_cases(&mut out, program, "organ.fx", "organ.fx", FX_MORPH);
    }
    for (l, bit) in [("a", 4), ("b", 5), ("c", 6)] {
        let layer = format!("synth.layer_{l}");
        if layer_sounds(program, &layer, bit) {
            block_cases(&mut out, program, "synth", &layer, SYNTH);
            morph_cases(&mut out, program, "synth", &layer, SYNTH_MORPH);
            let fx = format!("synth.fx_{l}");
            block_cases(&mut out, program, "synth.fx", &fx, FX);
            morph_cases(&mut out, program, "synth.fx", &fx, FX_MORPH);
        }
    }
    for (l, bit) in [("a", 2), ("b", 3)] {
        if layer_sounds(program, &format!("piano.layer_{l}"), bit) {
            let fx = format!("piano.fx_{l}");
            block_cases(&mut out, program, "piano.fx", &fx, FX);
        }
    }
    out
}

/// The program with the change of `case`.
pub fn apply(program: &Value, case: &Case) -> Value {
    let mut p = program.clone();
    let path = format!("{}.{}", case.block, case.path);
    set(&mut p, &path, case.new.clone());
    p
}

fn note(frame: usize, note: u8, velocity: u8) -> TimedEvent {
    let event = if velocity == 0 {
        MidiEvent::NoteOff {
            channel: 0,
            note,
            velocity: 0,
        }
    } else {
        MidiEvent::NoteOn {
            channel: 0,
            note,
            velocity,
        }
    };
    TimedEvent { frame, event }
}

/// Frames of one take at 48 kHz (2.5 s).
pub const FRAMES: usize = 120_000;

/// Soft and hard notes, an overlapped note (legato, glide, priority) and a second chord.
pub fn script(morph: bool) -> Vec<TimedEvent> {
    let ms = |t: usize| t * 48;
    let mut v = vec![
        note(0, 48, 50),
        note(ms(100), 55, 115),
        note(ms(200), 64, 80),
        note(ms(700), 48, 0),
        note(ms(800), 67, 100),
        // the sounding note goes while two keys stay down: note priority picks the return
        note(ms(1100), 67, 0),
        note(ms(1300), 55, 0),
        note(ms(1300), 64, 0),
        note(ms(1400), 72, 100),
        note(ms(1420), 76, 40),
        note(ms(1900), 72, 0),
        note(ms(1900), 76, 0),
    ];
    if morph {
        for (controller, value) in [(1, 127), (11, 127)] {
            v.push(TimedEvent {
                frame: 0,
                event: MidiEvent::ControlChange {
                    channel: 0,
                    controller,
                    value,
                },
            });
        }
        v.push(TimedEvent {
            frame: 0,
            event: MidiEvent::ChannelAftertouch {
                channel: 0,
                pressure: 127,
            },
        });
    }
    v
}

/// RMS of the difference of two takes against the RMS of `with`, in dB (floor -200); `None` when
/// `with` is silent, so there is no signal to compare against.
pub fn difference_db(with: (&[f32], &[f32]), without: (&[f32], &[f32])) -> Option<f64> {
    let power = |a: &[f32]| a.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
    let diff = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| f64::from(x - y).powi(2))
            .sum::<f64>()
    };
    let signal = power(with.0) + power(with.1);
    if signal / (2.0 * with.0.len().max(1) as f64) < 1e-10 {
        return None;
    }
    let d = diff(with.0, without.0) + diff(with.1, without.1);
    Some((10.0 * (d / signal).max(1e-20).log10()).max(-200.0))
}

/// The summary of one option over the programs that use it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub name: String,
    pub programs: usize,
    pub silent: usize,
    pub near: usize,
    pub median_db: f64,
    pub max_db: f64,
}

/// Summarises `(option, program, difference)`; a program counts once, with its loudest layer.
pub fn summary(results: &[(String, String, f64)]) -> Vec<Row> {
    let mut by: std::collections::BTreeMap<&str, std::collections::BTreeMap<&str, f64>> =
        Default::default();
    for (name, program, db) in results {
        let e = by
            .entry(name)
            .or_default()
            .entry(program)
            .or_insert(f64::NEG_INFINITY);
        *e = e.max(*db);
    }
    by.into_iter()
        .map(|(name, programs)| {
            let mut d: Vec<f64> = programs.into_values().collect();
            d.sort_by(f64::total_cmp);
            Row {
                name: name.into(),
                programs: d.len(),
                silent: d.iter().filter(|&&x| x <= SILENT_DB).count(),
                near: d.iter().filter(|&&x| x <= NEAR_SILENT_DB).count(),
                median_db: d[d.len() / 2],
                max_db: d[d.len() - 1],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::cbin::ProgramDecoded;

    fn program() -> Value {
        let mut p: Value =
            serde_json::from_str(&ProgramDecoded::default().to_json().unwrap()).unwrap();
        set(&mut p, "synth.layer_a.enabled", json!(true));
        set(&mut p, "synth.layer_a.level", json!(1.0));
        set(&mut p, "synth.layer_a.legato", json!(true));
        set(&mut p, "synth.layer_a.filter_on", json!(false));
        set(&mut p, "synth.layer_a.filter_resonance", json!(0.5));
        p
    }

    #[test]
    fn a_used_option_is_a_case_and_a_gated_one_is_not() {
        let names: Vec<String> = cases(&program()).into_iter().map(|c| c.name).collect();
        assert!(names.iter().any(|n| n == "synth.legato"), "{names:?}");
        assert!(!names.iter().any(|n| n == "synth.filter_resonance"));
        assert!(!names.iter().any(|n| n == "synth.mono"));
    }

    #[test]
    fn a_layer_outside_the_scene_is_not_used() {
        let mut p = program();
        set(&mut p, "global.scene_1_mask", json!(1));
        assert!(!cases(&p).iter().any(|c| c.block == "synth.layer_a"));
        set(&mut p, "global.scene_1_mask", json!(1 << 4));
        assert!(cases(&p).iter().any(|c| c.block == "synth.layer_a"));
    }

    #[test]
    fn vibrato_mode_is_compared_with_the_controllers() {
        let mut p = program();
        set(&mut p, "synth.layer_a.vibrato_mode", json!(2));
        let c = cases(&p)
            .into_iter()
            .find(|c| c.name == "synth.vibrato_mode");
        assert!(c.is_some_and(|c| c.morph));
    }

    #[test]
    fn a_case_changes_one_field_and_the_program_still_decodes() {
        let p = program();
        let case = cases(&p)
            .into_iter()
            .find(|c| c.name == "synth.legato")
            .unwrap();
        let changed = apply(&p, &case);
        assert_eq!(get(&changed, "synth.layer_a.legato"), Some(&json!(false)));
        assert_ne!(changed, p);
        ProgramDecoded::from_json(&changed.to_string()).unwrap();
    }

    #[test]
    fn every_field_exists_in_a_decoded_program() {
        let p: Value = serde_json::from_str(&ProgramDecoded::default().to_json().unwrap()).unwrap();
        let blocks: [(&str, &[Field]); 4] = [
            ("synth.layer_a", SYNTH),
            ("synth.fx_a", FX),
            ("organ", ORGAN),
            ("global", GLOBAL),
        ];
        for (block, fields) in blocks {
            for field in fields {
                let path = format!("{block}.{}", field.path);
                // `raw` is only there for a program read from a file
                if field.path.starts_with("raw.") {
                    continue;
                }
                assert!(get(&p, &path).is_some(), "{path}");
            }
        }
        for m in SYNTH_MORPH {
            assert!(
                get(&p, &format!("synth.layer_a.{m}.wheel")).is_some(),
                "{m}"
            );
        }
        for m in FX_MORPH {
            assert!(get(&p, &format!("synth.fx_a.{m}.wheel")).is_some(), "{m}");
        }
    }

    #[test]
    fn the_difference_is_read_against_the_signal() {
        let a = [0.5f32; 64];
        let b = [0.25f32; 64];
        assert_eq!(difference_db((&a, &a), (&a, &a)), Some(-200.0));
        let d = difference_db((&a, &a), (&b, &b)).unwrap();
        assert!((d + 6.02).abs() < 0.01, "{d}");
        assert_eq!(difference_db((&[0.0; 64], &[0.0; 64]), (&a, &a)), None);
    }

    #[test]
    fn a_program_counts_once_with_its_loudest_layer() {
        let r = |n: &str, p: &str, d: f64| (n.to_string(), p.to_string(), d);
        let rows = summary(&[r("x", "p", -90.0), r("x", "p", -10.0), r("x", "q", -70.0)]);
        assert_eq!((rows[0].programs, rows[0].silent, rows[0].near), (2, 1, 1));
        assert_eq!(rows[0].max_db, -10.0);
    }

    #[test]
    fn the_script_sends_the_controllers_only_for_morphs() {
        assert!(script(false).iter().all(|e| e.frame < FRAMES));
        assert_eq!(script(true).len(), script(false).len() + 3);
    }
}
