//! Ballistics of the top bar level meter and the frame rate it asks for while it moves.

use egui::{Context, Id};
use std::time::Duration;

/// Frame rate the constants below are written for, and the cap of the meter's own repaints.
///
/// ASSUMED: 60 Hz, the Phase 6b repaint budget (`docs/ROADMAP.md` B13).
const FRAME_HZ: f32 = 60.0;
/// Share of the gap to a louder level closed in one 60 Hz frame. ASSUMED (tuned by eye).
const ATTACK: f32 = 0.55;
/// Level kept after one 60 Hz frame of release. ASSUMED (tuned by eye).
const RELEASE: f32 = 0.88;
/// Longest step one frame integrates, so a meter that slept does not jump.
const MAX_DT: f32 = 0.1;

/// Peak below which the meter shows silence.
const SILENT_PEAK: f32 = 0.002;
/// Displayed level below which the meter is at rest.
const RESTING: f32 = 0.004;

/// The level to draw for the current block peak `raw_peak`. While it moves it asks for the next
/// frame after one 60 Hz period, never at once.
pub fn level(ctx: &Context, raw_peak: f32) -> f32 {
    let raw_peak = raw_peak.clamp(0.0, 1.0);
    // The level of the sound itself: a held note that has decayed shows a low level
    // (issue #968), no stand-in value while keys are down.
    let target = if raw_peak > SILENT_PEAK {
        raw_peak.powf(0.55).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let id = Id::new("ndm1_live_meter_level");
    let (now, predicted) = ctx.input(|i| (i.time, i.predicted_dt));
    let (prev, then): (f32, f64) = ctx
        .data(|d| d.get_temp(id))
        .unwrap_or((0.0, now - f64::from(1.0 / FRAME_HZ)));
    let frames = ((now - then) as f32).clamp(0.0, MAX_DT) * FRAME_HZ;
    let cur = if target > prev {
        prev + (target - prev) * (1.0 - (1.0 - ATTACK).powf(frames))
    } else {
        let decayed = prev * RELEASE.powf(frames);
        if decayed < RESTING && target <= SILENT_PEAK {
            0.0
        } else {
            decayed.max(target)
        }
    };
    ctx.data_mut(|d| d.insert_temp(id, (cur, now)));
    if cur > RESTING || target > RESTING {
        // egui takes `predicted_dt` off the delay it is asked for.
        ctx.request_repaint_after(Duration::from_secs_f32(1.0 / FRAME_HZ + predicted));
    }
    cur
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One pass at `time`; returns the level and the delay egui will wait.
    fn pass(ctx: &Context, time: f64, peak: f32) -> (f32, Duration) {
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut shown = 0.0;
        let out = ctx.run(input, |ctx| shown = level(ctx, peak));
        (
            shown,
            out.viewport_output[&egui::ViewportId::ROOT].repaint_delay,
        )
    }

    #[test]
    fn a_moving_meter_asks_for_60_hz_and_a_resting_one_for_nothing() {
        let ctx = Context::default();
        for i in 0..8 {
            pass(&ctx, f64::from(i) / 60.0, 0.0);
        }
        assert_eq!(pass(&ctx, 1.0, 0.0).1, Duration::MAX, "silence");
        let mut delay = Duration::ZERO;
        for i in 0..8 {
            delay = pass(&ctx, 2.0 + f64::from(i) / 60.0, 0.8).1;
        }
        assert!((delay.as_secs_f32() - 1.0 / 60.0).abs() < 1e-3, "{delay:?}");
    }

    #[test]
    fn the_release_takes_the_same_time_at_any_frame_rate() {
        let after = |hz: u32| {
            let ctx = Context::default();
            for i in 0..hz {
                pass(&ctx, f64::from(i) / f64::from(hz), 1.0);
            }
            let mut shown = 0.0;
            for i in 0..=hz / 5 {
                shown = pass(
                    &ctx,
                    1.0 - 1.0 / f64::from(hz) + f64::from(i) / f64::from(hz),
                    0.0,
                )
                .0;
            }
            shown
        };
        let (slow, fast) = (after(30), after(120));
        assert!((slow - fast).abs() < 0.02, "{slow} {fast}");
    }
}
