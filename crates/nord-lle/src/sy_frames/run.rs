//! One note of a sample program through the firmware images, tapped at the SY.

use super::{compare, native_step, Native, Report, VoiceTap};
use crate::engine::{LleEngine, Precision};
use crate::golden::fw::FirmwareWorld;
use crate::golden::scenario::find;
use crate::golden::world::World;
use crate::sample_pcm::{ring_of_payload, ring_pcm, stroke_tail};
use crate::tier_chips::TieredChips;
use crate::tiers::EngineTiers;
use nord_core::cbin::sample::{parse_nsmp_chunks, Nsmp4Instrument};
use nord_core::lle_io::{LleEvent, LleInput};

/// The note to play.
#[derive(Clone, Copy, Debug)]
pub struct Note {
    pub key: u8,
    pub velocity: u8,
    /// ARM ticks of the run (24,000 a second).
    pub ticks: u64,
    /// The run stops after this many interrupts of the voice (the synthetic stroke ends).
    pub interrupts: usize,
}

/// What a run found.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub report: Report,
    pub interrupts: Vec<super::Interrupt>,
}

/// Root key and native rate of the stroke that serves the note, and its header.
fn zone_of(file: &[u8], key: u8, velocity: u8) -> Result<(u8, u16), String> {
    let inst = Nsmp4Instrument::parse(file).map_err(|e| format!("{e:?}"))?;
    let zone = inst
        .find_zone(key, velocity)
        .ok_or_else(|| format!("no zone for note {key} velocity {velocity}"))?;
    let chunks = parse_nsmp_chunks(file).map_err(|e| format!("{e:?}"))?;
    let stroke = chunks
        .iter()
        .find(|c| &c.tag == b"\0stk" && c.payload.get(..4) == Some(&zone.stroke_id.to_be_bytes()))
        .ok_or("no stroke")?;
    let rate = stroke
        .payload
        .get(6..8)
        .ok_or("stroke shorter than its header")?;
    Ok((zone.root_key, u16::from_be_bytes([rate[0], rate[1]])))
}

/// Plays `note` on the `sy-key` program of `world` with `file` as its sample, and compares the SY
/// frame words with the native decoder, tail filter, kernels and step. `reference` is the `\0stk`
/// payload the native side decodes in place of the file's stroke (the synthetic blocks of
/// `splice_stroke`, which leave the rest of the carrier stroke unreadable).
pub fn run(
    world: &mut FirmwareWorld,
    file: &[u8],
    reference: Option<&[u8]>,
    note: Note,
) -> Result<Outcome, String> {
    let (root, rate) = zone_of(file, note.key, note.velocity)?;
    let tail = stroke_tail(file, note.key, note.velocity)?;
    let pcm = match reference {
        Some(payload) => ring_of_payload(payload, tail.0, tail.1)?,
        None => ring_pcm(file, note.key, note.velocity, tail.0, tail.1)?,
    };
    let sc = find("sy-key").ok_or("no sy-key scenario")?;
    world.replace_sample(sc, file.to_vec())?;
    let built = world.build(sc)?;
    let TieredChips { chips, handles } = built.chips;
    let mut engine = LleEngine::new(built.arm, chips, built.routes, Precision::Exact)
        .map_err(|e| e.to_string())?;
    engine.attach_handles(handles).map_err(|e| e.to_string())?;
    engine
        .set_tiers(EngineTiers::BASELINE)
        .map_err(|e| e.to_string())?;
    let sy = engine
        .node_names()
        .iter()
        .position(|n| n == "sy")
        .ok_or("no SY chip")?;
    let mut events = world.events(sc, note.ticks).into_iter().peekable();
    let mut tap = VoiceTap::default();
    for t in 0..note.ticks {
        while let Some((_, event)) = events.next_if(|(at, _)| *at <= t) {
            engine.handle_event(match event {
                LleEvent::NoteOn { channel, .. } => LleEvent::NoteOn {
                    channel,
                    note: note.key,
                    velocity: note.velocity,
                },
                LleEvent::NoteOff {
                    channel, velocity, ..
                } => LleEvent::NoteOff {
                    channel,
                    note: note.key,
                    velocity,
                },
                other => other,
            });
        }
        engine.step().map_err(|e| e.to_string())?;
        let core = engine.bus.nodes_mut()[sy]
            .core_mut()
            .ok_or("the SY node has no core")?;
        tap.sample(core);
        if tap.interrupts.len() >= note.interrupts {
            break;
        }
    }
    if tap.interrupts.is_empty() {
        return Err("no SY voice played".into());
    }
    let report = compare(
        &tap.interrupts,
        &Native {
            pcm: &pcm,
            key: note.key,
            step: native_step(note.key, root, f64::from(rate)),
        },
    );
    Ok(Outcome {
        report,
        interrupts: tap.interrupts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_no_sample_has_no_zone() {
        assert!(zone_of(b"not a sample", 60, 100).is_err());
    }
}
