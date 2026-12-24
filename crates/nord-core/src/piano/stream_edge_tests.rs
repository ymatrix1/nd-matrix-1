//! `PianoLayer::firmware_stream_edges` end to end (`stream_edge`): what a render hears at the
//! start and the loop seam of a stroke, and that nothing else moves.

use super::stream_edge::LEAD;
use super::{NpnoSound, PianoLayer, SampleInterp};
use crate::piano::q31_kernel::Y_PER_UNIT;
use std::sync::Arc;

/// A stroke at the engine rate (step 1), integer PCM, with a record history and a loop whose
/// samples after the loop end differ from those after the loop start.
fn sound(history: Option<[i32; 4]>, loop_points: Option<(usize, usize)>) -> Arc<NpnoSound> {
    let fs = 48_000.0;
    let pcm: Vec<f32> = (0..400)
        .map(|i| ((i * 37) % 101 - 50) as f32 * 40.0 / Y_PER_UNIT)
        .collect();
    let mut snd = NpnoSound::new_synthetic("t", 69, &pcm, fs);
    let st = &mut snd.strokes[0];
    st.integer_pcm = true;
    st.hw_history = history.map(|h| [h.map(|y| y as f32 / Y_PER_UNIT); 2]);
    st.loop_start = loop_points.map(|l| l.0);
    st.loop_end = loop_points.map(|l| l.1);
    Arc::new(snd)
}

fn render(edges: bool, interp: SampleInterp, snd: Arc<NpnoSound>, note: u8) -> Vec<f32> {
    let mut p = PianoLayer::new(48_000.0);
    p.string_resonance_enabled = false;
    p.pedal_noise_enabled = false;
    p.sample_interp = interp;
    p.firmware_stream_edges = edges;
    p.set_sound(Some(snd));
    p.note_on(note, 100);
    (0..600).map(|_| p.render_frame()[0]).collect()
}

fn differing(a: &[f32], b: &[f32]) -> Vec<usize> {
    (0..a.len()).filter(|&i| a[i] != b[i]).collect()
}

/// Read position of each output frame for note 70 with the edges on (one semitone up, so the
/// kernel runs at fractional phases; at phase 0 it passes one sample through and no other tap
/// matters). The voice starts `LEAD` positions early.
fn positions(loop_points: Option<(usize, usize)>, frames: usize) -> Vec<f64> {
    let step = f64::from(2.0f32.powf(1.0 / 12.0));
    std::iter::successors(Some(-(LEAD as f64)), |p| {
        let next = p + step;
        Some(match loop_points {
            Some((ls, le)) => super::sample_loop::wrap(next, ls, le),
            None => next,
        })
    })
    .take(frames)
    .collect()
}

#[test]
fn the_history_is_heard_only_in_the_first_positions() {
    let a = sound(Some([3000, -3000, 3000, -3000]), None);
    let b = sound(Some([0; 4]), None);
    let (a, b) = (
        render(true, SampleInterp::SmpQ31Hw, a, 70),
        render(true, SampleInterp::SmpQ31Hw, b, 70),
    );
    let d = differing(&a, &b);
    let pos = positions(None, a.len());
    assert!(!d.is_empty() && d.iter().all(|&i| pos[i] < 2.0), "{d:?}");
}

/// At step 1 (note 69 at the engine rate) the render with the edges is the render without them
/// four frames later: the hardware plays four positions before position 0.
#[test]
fn a_voice_starts_four_positions_early() {
    let snd = sound(Some([3000, -3000, 3000, -3000]), None);
    let off = render(false, SampleInterp::SmpQ31Hw, snd.clone(), 69);
    let on = render(true, SampleInterp::SmpQ31Hw, snd, 69);
    let late: Vec<usize> = (2..200).filter(|&i| on[i + LEAD] != off[i]).collect();
    assert!(late.is_empty(), "{late:?}");
    assert!(on[..LEAD].iter().any(|&v| v != 0.0), "history is audible");
}

/// The hardware never reads the file past the loop end.
#[test]
fn a_looped_note_reads_the_loop_start_after_the_loop_end() {
    let lp = Some((100, 200));
    let snd = sound(Some([0; 4]), lp);
    let mut other = (*snd).clone();
    let mut pcm = other.strokes[0].pcm.to_vec();
    pcm[200..].iter_mut().for_each(|v| *v = -*v);
    other.strokes[0].pcm = pcm.into();
    let other = Arc::new(other);
    let render_both = |edges| {
        let a = render(edges, SampleInterp::SmpQ31Hw, snd.clone(), 70);
        let b = render(edges, SampleInterp::SmpQ31Hw, other.clone(), 70);
        differing(&a, &b)
    };
    assert_eq!(render_both(true), Vec::<usize>::new());
    assert!(!render_both(false).is_empty());
}

#[test]
fn a_fractional_step_changes_the_seam_on_both_interpolators() {
    for interp in [SampleInterp::SmpQ31, SampleInterp::SmpQ31Hw] {
        let snd = sound(Some([0; 4]), Some((100, 200)));
        let off = render(false, interp, snd.clone(), 70);
        let on = render(true, interp, snd, 70);
        assert!(differing(&off, &on).iter().any(|&i| i > 2), "{interp:?}");
    }
}

#[test]
fn switching_the_edges_off_during_the_lead_keeps_the_voice() {
    let mut p = PianoLayer::new(48_000.0);
    p.firmware_stream_edges = true;
    p.set_sound(Some(sound(Some([3000; 4]), None)));
    p.note_on(70, 100);
    p.render_frame();
    p.firmware_stream_edges = false;
    let heard = (0..200).map(|_| p.render_frame()[0]).any(|v| v != 0.0);
    assert!(heard);
}

/// The firmware voice list (a sound with a level model) builds its voices separately: they take
/// the lead too.
#[test]
fn the_voices_of_the_firmware_list_take_the_lead() {
    let image = super::npno_level::test_image(69, &[(0, 40, 0)], 0);
    let mut snd = (*sound(Some([3000; 4]), None)).clone();
    snd.firmware_level = super::npno_level::NpnoLevel::parse(&image).map(Arc::new);
    let mut p = PianoLayer::new(48_000.0);
    p.firmware_velocity_level = true;
    p.firmware_stream_edges = true;
    p.set_sound(Some(Arc::new(snd)));
    p.note_on(69, 100);
    let starts: Vec<f64> = p
        .voices
        .iter()
        .filter(|v| v.active)
        .map(|v| v.sample_pos)
        .collect();
    assert!(
        !starts.is_empty() && starts.iter().all(|&s| s == -4.0),
        "{starts:?}"
    );
}

#[test]
fn cubic_and_strokes_without_a_record_are_untouched() {
    for (history, interp) in [
        (None, SampleInterp::SmpQ31Hw),
        (Some([3000; 4]), SampleInterp::Cubic),
    ] {
        let snd = sound(history, Some((100, 200)));
        assert_eq!(
            render(false, interp, snd.clone(), 70),
            render(true, interp, snd, 70),
            "{interp:?}"
        );
    }
}

#[test]
fn the_switch_is_on_by_default() {
    assert!(PianoLayer::new(48_000.0).firmware_stream_edges);
}
