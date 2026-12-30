//! A player at the panel, for the behaviour tests: the shipped default engine with one layer on,
//! keys and controllers as MIDI, and what comes out of the main outputs. Synthetic sounds only,
//! so every test runs in CI without firmware data.
#![allow(dead_code)] // each test binary uses its own part

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use nord_core::engine::Stage4Engine;
use nord_core::fx::ReverbModel;
use nord_core::midi::{cc, MidiEvent};
use nord_core::morph::LayerId;
use nord_core::piano::NpnoSound;
use nord_core::render_opts::FirmwareOptions;

/// ASSUMED: fixture host rate, the common desktop rate.
pub const RATE: f32 = 48_000.0;

/// ASSUMED: two settings count as audibly different when the difference of their short-time
/// magnitude spectra is within 30 dB of the sound itself. No listening test sets it; it is far
/// above the render's repeatability (the same setting twice differs by nothing at all).
pub const AUDIBLE_DB: f32 = -30.0;

/// ASSUMED: a released sound counts as gone 60 dB under the level it had while held.
pub const SILENT_DB: f32 = -60.0;

/// Frames of one spectrum of [`difference_db`].
const WINDOW: usize = 2048;

pub type Audio = Vec<[f32; 2]>;

/// ASSUMED: fixture piano, twelve harmonics of middle C (amplitude `1/n`) that die away with a
/// 3 s time constant, 8 s long, no loop. Not a measurement of any piano.
pub fn piano_sound() -> Arc<NpnoSound> {
    let pcm: Vec<f32> = (0..(8.0 * RATE) as usize)
        .map(|i| {
            let t = i as f32 / RATE;
            let partials: f32 = (1..=12)
                .map(|n| (TAU * 261.63 * n as f32 * t).sin() / n as f32)
                .sum();
            0.3 * (-t / 3.0).exp() * partials
        })
        .collect();
    Arc::new(NpnoSound::new_synthetic("behaviour", 60, &pcm, RATE))
}

/// ASSUMED: the host block of the fixture, a common low latency buffer.
const BLOCK: usize = 128;

/// The engine as the apps start it, with only `layer` switched on and a dry, plain panel: the
/// boot state's reverb, organ percussion and rotary speaker are switched off, so that a test
/// hears them when it switches them on.
pub fn rig(layer: LayerId) -> Stage4Engine {
    let mut e = Stage4Engine::new(RATE);
    e.reserve_audio_stages();
    FirmwareOptions::default().apply_exact(&mut e);
    e.scene.scene_1_mask = 1 << layer as u8;
    e.piano_a.set_sound(Some(piano_sound()));
    e.organ_a.drawbars = [8, 6, 8, 4, 0, 0, 0, 0, 0];
    e.organ_a.percussion_enabled = false;
    e.organ_a.rotary_enabled = false;
    for chain in &mut e.fx_chains {
        chain.reverb_model = ReverbModel::Off;
    }
    e
}

pub fn press(e: &mut Stage4Engine, note: u8, velocity: u8) {
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note,
        velocity,
    });
}

pub fn release(e: &mut Stage4Engine, note: u8) {
    e.handle_midi(MidiEvent::NoteOff {
        channel: 0,
        note,
        velocity: 0,
    });
}

pub fn control(e: &mut Stage4Engine, controller: u8, value: u8) {
    e.handle_midi(MidiEvent::ControlChange {
        channel: 0,
        controller,
        value,
    });
}

pub fn sustain(e: &mut Stage4Engine, down: bool) {
    control(e, cc::SUSTAIN_PEDAL, if down { 127 } else { 0 });
}

pub fn render(e: &mut Stage4Engine, seconds: f32) -> Audio {
    let frames = (seconds * RATE) as usize;
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    for (l, r) in left.chunks_mut(BLOCK).zip(right.chunks_mut(BLOCK)) {
        e.process_block(l, r);
    }
    left.into_iter().zip(right).map(|(l, r)| [l, r]).collect()
}

pub fn rms(x: &[[f32; 2]]) -> f32 {
    let sum: f32 = x.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum();
    (sum / (2 * x.len().max(1)) as f32).sqrt()
}

/// Level of the next 0.25 s after `seconds`, in dB against `reference`.
pub fn level_after_db(e: &mut Stage4Engine, seconds: f32, reference: f32) -> f32 {
    render(e, seconds);
    20.0 * (rms(&render(e, 0.25)) / reference + 1e-12).log10()
}

/// In-place radix-2 FFT, `re.len()` a power of two.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (-TAU * k as f32 / len as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                (re[a], im[a]) = (re[a] + tr, im[a] + ti);
            }
        }
        len <<= 1;
    }
}

fn magnitudes(x: &[[f32; 2]], channel: usize) -> Vec<f32> {
    let mut re: Vec<f32> = (0..WINDOW)
        .map(|i| {
            let hann = 0.5 - 0.5 * (2.0 * PI * i as f32 / WINDOW as f32).cos();
            x[i][channel] * hann
        })
        .collect();
    let mut im = vec![0.0; WINDOW];
    fft(&mut re, &mut im);
    (0..=WINDOW / 2).map(|i| re[i].hypot(im[i])).collect()
}

/// How much `changed` differs from `reference` in level, spectrum and timing, in dB against
/// `reference`. Phase alone does not count: the short-time magnitude spectra are compared.
pub fn difference_db(reference: &[[f32; 2]], changed: &[[f32; 2]]) -> f32 {
    assert_eq!(reference.len(), changed.len());
    let (mut diff, mut total) = (0.0f64, 0.0f64);
    let changed = changed.as_chunks::<WINDOW>().0;
    for (a, b) in reference.as_chunks::<WINDOW>().0.iter().zip(changed) {
        for channel in 0..2 {
            for (x, y) in magnitudes(a, channel).iter().zip(magnitudes(b, channel)) {
                diff += f64::from(x - y).powi(2);
                total += f64::from(*x).powi(2);
            }
        }
    }
    (10.0 * (diff / total + 1e-20).log10()) as f32
}

/// A named panel change.
pub type Change = (&'static str, fn(&mut Stage4Engine));

/// Plays `play` on `setup` as it stands and again after each change, and fails with every change
/// that stays under [`AUDIBLE_DB`].
pub fn assert_each_is_heard(
    setup: impl Fn() -> Stage4Engine,
    play: impl Fn(&mut Stage4Engine) -> Audio,
    changes: &[Change],
) {
    let reference = play(&mut setup());
    assert!(rms(&reference) > 1e-3, "the reference is silent");
    assert_eq!(
        reference,
        play(&mut setup()),
        "the render must repeat, or a difference means nothing"
    );
    let unheard: Vec<String> = changes
        .iter()
        .filter_map(|(name, change)| {
            let mut e = setup();
            change(&mut e);
            let db = difference_db(&reference, &play(&mut e));
            eprintln!("{name}: {db:.1} dB");
            (db.is_nan() || db < AUDIBLE_DB).then(|| format!("{name} ({db:.1} dB)"))
        })
        .collect();
    assert!(unheard.is_empty(), "not heard: {unheard:?}");
}

/// Like [`assert_each_is_heard`] for the alternatives of one selector: every one is also heard
/// apart from every other, so that two settings that sound alike fail.
pub fn assert_all_differ(
    setup: impl Fn() -> Stage4Engine,
    play: impl Fn(&mut Stage4Engine) -> Audio,
    changes: &[Change],
) {
    assert_each_is_heard(&setup, &play, changes);
    let renders: Vec<(&str, Audio)> = changes
        .iter()
        .map(|(name, change)| {
            let mut e = setup();
            change(&mut e);
            (*name, play(&mut e))
        })
        .collect();
    let mut alike = Vec::new();
    for (i, (a, first)) in renders.iter().enumerate() {
        for (b, second) in &renders[i + 1..] {
            let db = difference_db(first, second);
            if db.is_nan() || db < AUDIBLE_DB {
                alike.push(format!("{a} and {b} ({db:.1} dB)"));
            }
        }
    }
    assert!(alike.is_empty(), "sound alike: {alike:?}");
}

/// Holds middle C for one second and lets it go for half a second.
pub fn one_note(e: &mut Stage4Engine) -> Audio {
    press(e, 60, 90);
    let mut out = render(e, 1.0);
    release(e, 60);
    out.extend(render(e, 0.5));
    out
}
