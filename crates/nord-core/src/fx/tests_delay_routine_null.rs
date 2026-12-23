//! End to end null of the engine delay against the routine port [`FwDelay`] (`0x1206B0`, held to
//! the `sharc-fx` oracle by `fw_delay::tests`), in Digital mode, where the ARM's words leave no
//! waveshaper and an identity damping filter (`docs/research/fx-delay-line.md` s1).
//!
//! Both run at the rate of a piano unit. The reference gets its own ring of packed words: a tap of
//! `D - 2` frames, because the routine filters and writes a send one call (two frames) after it
//! makes it, so its first echo lands `D` frames after the input, like the engine's.

use super::fw_delay::{ctx, DelayIo, FwDelay};
use super::fw_delay_analog::DelayUnit;
use super::fw_delay_fb::{design_rate, feedback_poles, SendMatrix};
use super::{fw_map, DelayFilterMode, LayerFxChain};
use crate::organ::FIRMWARE_FRAME_RATE_HZ;

const FS: f32 = FIRMWARE_FRAME_RATE_HZ as f32;
/// Delay in frames of the engine chain (12.5 ms at the unit rate).
const D: usize = 542;
/// Frames of one run: the burst and about eight repeats.
const N: usize = 4400;

/// A deterministic noise burst on both channels, then silence.
fn input() -> Vec<[f32; 2]> {
    let mut seed = 0x1234_5678_u32;
    let mut next = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
    };
    (0..N)
        .map(|n| if n < 300 { [next(), next()] } else { [0.0; 2] })
        .collect()
}

#[derive(Debug, Clone, Copy)]
struct Case {
    filter: DelayFilterMode,
    feedback: f32,
    mix: f32,
    ping_pong: bool,
}

/// Wet output (output minus dry) of the routine port.
fn routine(case: Case, x: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let ui = fw_map::unit_to_ui(case.mix);
    let (dry, send) = (fw_map::delay_dry(ui), fw_map::delay_send(ui));
    let fb = case.feedback;
    let m = if case.ping_pong {
        SendMatrix::ping_pong(send, fb)
    } else {
        SendMatrix {
            g_in: send,
            ll: fb,
            rr: fb,
            xl: 0.0,
            xr: 0.0,
            rl: 0.0,
            lr: 0.0,
        }
    };
    let (a1, a2) = feedback_poles(case.filter, fb, design_rate(FS, true));
    let mut fw = FwDelay::default();
    for (target, state, v) in [
        (4, -0x20, dry),
        (-0x1B, -0x14, m.g_in),
        (-0x1A, -0x12, m.ll),
        (-0x19, -0x11, m.rr),
        (-0x18, -0x10, m.xl),
        (-0x17, -0xF, m.xr),
        (-0x16, -0xE, m.rl),
        (-0x15, -0xD, m.lr),
        (-0xB, -7, a1),
        (-0xA, -6, a2),
    ] {
        fw.set_value(target, v);
        fw.set_value(state, v);
    }
    let decay = f32::from_bits(0x3F7F_F2E4);
    for (offset, v) in [
        (ctx::FILTER[0], 1.0),
        (ctx::RATIO, 1.0),
        (ctx::RATIO + 1, 1.0),
        (ctx::RATIO_K, decay),
        (ctx::METER_DECAY, decay),
        (ctx::RATIO_HI_LO[0], 1.5),
        (ctx::RATIO_HI_LO[1], 0.25),
    ] {
        fw.set_value(offset, v);
    }
    // weights 0x40 words above the samples and left at 0: the tap is the second word
    let mut words = *fw.words();
    words[(ctx::WEIGHT_OFFSET + 0x20) as usize] = 0x40;
    let mut fw = FwDelay::from_words(words);

    let (write_base, read_base, tap) = (0, 0x80, D - 2);
    let mut line = vec![0u32; 0x100];
    let mut ring = vec![0u32; N + 2];
    let mut sends = [0.0; 4];
    let mut wet = Vec::with_capacity(N);
    for n in (0..N).step_by(2) {
        for frame in 0..2 {
            line[read_base + 0x28 * frame + 1] =
                (n + frame).checked_sub(tap).map_or(0, |i| ring[i]);
        }
        let mut frames = [x[n][0], x[n][1], x[n + 1][0], x[n + 1][1]];
        fw.process(&mut DelayIo {
            frames: &mut frames,
            sends: &mut sends,
            line: &mut line,
            write_base,
            read_base,
            shaper: &[0.0; 3],
            shaper_center: 1,
        });
        ring[n] = line[write_base];
        ring[n + 1] = line[write_base + 0x14];
        for f in 0..2 {
            wet.push([0, 1].map(|ch| frames[2 * f + ch] - x[n + f][ch] * dry));
        }
    }
    wet
}

/// Wet output of the engine chain with the firmware switches on.
fn chain(case: Case, x: &[[f32; 2]], latency: bool) -> Vec<[f32; 2]> {
    let mut c = LayerFxChain::new(48_000.0);
    c.sample_rate = FS; // the unit rate, not the canonical 48 kHz of a chain (D329)
    c.firmware_fx.delay_laws = true;
    c.firmware_fx.delay_time = false;
    c.firmware_fx.delay_line = true;
    c.firmware_fx.delay_fb_filter = true;
    c.firmware_fx.delay_fb_unit_rate = true;
    c.firmware_fx.delay_ping_pong = true;
    c.firmware_fx.delay_loop_latency = latency;
    c.delay_unit = DelayUnit::Piano;
    c.delay_enabled = true;
    c.delay_analog = false;
    c.delay_filter = case.filter;
    c.delay_feedback = case.feedback;
    c.delay_mix = case.mix;
    c.delay_ping_pong = case.ping_pong;
    c.delay_time_ms = D as f32 * 1000.0 / FS;
    c.snap_delay_time(120.0);
    let dry = fw_map::delay_dry(fw_map::unit_to_ui(case.mix));
    x.iter()
        .map(|&[l, r]| {
            let out = c.process_delay(l, r, 120.0, 1.0 / FS);
            [out[0] - l * dry, out[1] - r * dry]
        })
        .collect()
}

/// Level of `a - b` against `b` over `range`, in dB.
fn null_db(a: &[[f32; 2]], b: &[[f32; 2]], range: std::ops::Range<usize>) -> f64 {
    let (mut e, mut s) = (0.0f64, 0.0f64);
    for n in range {
        for ch in 0..2 {
            e += f64::from(a[n][ch] - b[n][ch]).powi(2);
            s += f64::from(b[n][ch]).powi(2);
        }
    }
    10.0 * (e / s.max(1e-30)).log10()
}

/// Every case of the four filters, both matrices and three feedbacks.
fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    for filter in [
        DelayFilterMode::Off,
        DelayFilterMode::Lp,
        DelayFilterMode::Hp,
        DelayFilterMode::Bp,
    ] {
        for ping_pong in [false, true] {
            for feedback in [0.0, 0.3, 0.8] {
                out.push(Case {
                    filter,
                    feedback,
                    mix: 0.5,
                    ping_pong,
                });
            }
        }
    }
    out
}

/// VERIFIED: over the first 4,400 frames (about eight repeats) the chain with the loop latency
/// nulls against the routine port in every case.
#[test]
fn with_the_loop_latency_the_chain_nulls_against_the_routine() {
    let x = input();
    for case in cases() {
        let want = routine(case, &x);
        let [with, without] = [true, false].map(|l| null_db(&chain(case, &x, l), &want, 0..N));
        println!("{case:?}: with {with:.1} dB, without {without:.1} dB");
        assert!(with < -30.0, "{case:?}: {with:.1} dB");
    }
}

/// Without it the first echo still nulls and the repeats do not: they are two frames apart per
/// round of the loop.
#[test]
fn without_the_latency_only_the_first_echo_nulls() {
    let x = input();
    let case = Case {
        filter: DelayFilterMode::Off,
        feedback: 0.8,
        mix: 0.5,
        ping_pong: false,
    };
    let (want, got) = (routine(case, &x), chain(case, &x, false));
    assert!(null_db(&got, &want, D..D + 300) < -35.0);
    assert!(null_db(&got, &want, 2 * D..2 * D + 300) > -6.0);
    // moved by one call the second repeat nulls
    let moved: Vec<[f32; 2]> = (0..N - 2).map(|n| want[n + 2]).collect();
    assert!(null_db(&got, &moved, 2 * D..2 * D + 280) < -30.0);
}
