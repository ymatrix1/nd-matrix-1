//! Stress scenarios: dense notes, pedal, voice stealing, program and parameter changes while the
//! engine sounds. Each finding is named after the last action before it.

use super::detect::{self, Kind};
use crate::cbin::ProgramDecoded;
use crate::engine::Stage4Engine;
use crate::midi::{cc, MidiEvent};
use crate::morph::MorphParameter;
use serde::Serialize;

/// What a scenario does at one frame.
#[derive(Debug, Clone)]
pub enum Action {
    Midi(MidiEvent),
    /// Load program `i` of the list given to [`run`] (the sounds stay).
    Program(usize),
    /// Set the fader of layer `i`.
    Level(usize, f32),
}

#[derive(Debug, Clone)]
pub struct Step {
    pub frame: usize,
    pub label: &'static str,
    pub action: Action,
}

#[derive(Debug, Clone)]
pub struct Scenario {
    pub name: &'static str,
    pub frames: usize,
    pub steps: Vec<Step>,
}

/// A finding with the channel it is on and the action that precedes it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Event {
    pub kind: Kind,
    pub frame: usize,
    pub channel: u8,
    pub size: f32,
    /// Label of the last step at or before the finding; `steady` when none is within
    /// [`NEAR`] frames.
    pub after: &'static str,
}

/// ASSUMED: a finding belongs to a step this close before it (43 ms at 48 kHz).
pub const NEAR: usize = 2048;

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub scenario: &'static str,
    pub events: Vec<Event>,
    pub peak: f32,
    /// Frames that would clip (`MasterBus::clamped_frames`).
    pub would_clip: u64,
}

fn note_on(note: u8, velocity: u8) -> Action {
    Action::Midi(MidiEvent::NoteOn {
        channel: 0,
        note,
        velocity,
    })
}

fn note_off(note: u8) -> Action {
    Action::Midi(MidiEvent::NoteOff {
        channel: 0,
        note,
        velocity: 0,
    })
}

fn control(controller: u8, value: u8) -> Action {
    Action::Midi(MidiEvent::ControlChange {
        channel: 0,
        controller,
        value,
    })
}

struct Builder(Vec<Step>);

impl Builder {
    fn at(&mut self, frame: usize, label: &'static str, action: Action) {
        self.0.push(Step {
            frame,
            label,
            action,
        });
    }

    fn done(mut self, name: &'static str, frames: usize) -> Scenario {
        self.0.sort_by_key(|s| s.frame);
        Scenario {
            name,
            frames,
            steps: self.0,
        }
    }
}

/// The scenarios at sample rate `fs`. `programs` is how many programs [`run`] will get.
pub fn scenarios(fs: f32, programs: usize) -> Vec<Scenario> {
    let ms = |t: usize| (fs as usize * t) / 1000;
    let chord = [48u8, 55, 60, 64, 67, 72];
    let mut out = Vec::new();

    let mut b = Builder(Vec::new());
    for i in 0..8 {
        for n in chord {
            b.at(ms(50 + i * 180), "note on", note_on(n + i as u8, 110));
            b.at(ms(150 + i * 180), "note off", note_off(n + i as u8));
        }
    }
    out.push(b.done("chords", ms(2000)));

    let mut b = Builder(Vec::new());
    b.at(ms(10), "pedal down", control(cc::SUSTAIN_PEDAL, 127));
    for i in 0..24u8 {
        let t = 50 + usize::from(i) * 50;
        b.at(ms(t), "note on", note_on(40 + i * 2, 100));
        b.at(ms(t + 30), "note off", note_off(40 + i * 2));
    }
    b.at(ms(1500), "pedal up", control(cc::SUSTAIN_PEDAL, 0));
    out.push(b.done("pedal", ms(2200)));

    let mut b = Builder(Vec::new());
    b.at(ms(10), "pedal down", control(cc::SUSTAIN_PEDAL, 127));
    for i in 0..140usize {
        let note = 30 + ((i * 7) % 72) as u8;
        b.at(ms(50 + i * 12), "note on (stealing)", note_on(note, 90));
        b.at(ms(56 + i * 12), "note off", note_off(note));
    }
    b.at(ms(1800), "pedal up", control(cc::SUSTAIN_PEDAL, 0));
    out.push(b.done("steal", ms(2400)));

    let mut b = Builder(Vec::new());
    for i in 0..20 {
        b.at(ms(50 + i * 60), "retrigger", note_on(60, 100));
        b.at(ms(90 + i * 60), "note off", note_off(60));
    }
    out.push(b.done("retrigger", ms(1600)));

    if programs > 1 {
        let mut b = Builder(Vec::new());
        for n in chord {
            b.at(ms(10), "note on", note_on(n, 100));
            b.at(ms(1700), "note off", note_off(n));
        }
        b.at(ms(600), "program change", Action::Program(1));
        for n in chord {
            b.at(ms(900), "note on after program", note_on(n + 2, 100));
            b.at(ms(1700), "note off", note_off(n + 2));
        }
        b.at(ms(1200), "program change", Action::Program(0));
        out.push(b.done("program", ms(2200)));
    }

    let mut b = Builder(Vec::new());
    for n in chord {
        b.at(ms(10), "note on", note_on(n, 100));
        b.at(ms(2900), "note off", note_off(n));
    }
    let changes: [(&'static str, Action); 12] = [
        ("cutoff jump", control(cc::SYNTH_FILTER_CUTOFF, 10)),
        ("cutoff jump", control(cc::SYNTH_FILTER_CUTOFF, 120)),
        ("resonance jump", control(cc::SYNTH_FILTER_RESONANCE, 110)),
        ("drawbar", control(cc::DRAWBAR_1_16, 0)),
        ("volume jump", control(cc::VOLUME, 30)),
        ("volume jump", control(cc::VOLUME, 127)),
        ("layer level", Action::Level(0, 0.0)),
        ("layer level", Action::Level(0, 1.0)),
        ("rotary speed", control(cc::ROTARY_SPEED, 127)),
        ("scene", control(cc::LAYER_SCENE, 127)),
        ("scene", control(cc::LAYER_SCENE, 0)),
        ("compressor", control(cc::MASTER_COMPRESSOR, 127)),
    ];
    for (i, (label, action)) in changes.into_iter().enumerate() {
        b.at(ms(300 + i * 200), label, action);
    }
    out.push(b.done("params", ms(3200)));
    out
}

/// Renders `scenario` on `engine` and analyses both channels.
pub fn run(engine: &mut Stage4Engine, scenario: &Scenario, programs: &[ProgramDecoded]) -> Report {
    let mut left = vec![0.0f32; scenario.frames];
    let mut right = vec![0.0f32; scenario.frames];
    let clipped_before = engine.master_bus.clamped_frames;
    let mut pos = 0;
    let mut next = 0;
    while pos < scenario.frames {
        while let Some(step) = scenario.steps.get(next).filter(|s| s.frame <= pos) {
            match &step.action {
                Action::Midi(e) => engine.handle_midi(*e),
                Action::Program(i) => {
                    if let Some(p) = programs.get(*i) {
                        engine.apply_program(p);
                    }
                }
                Action::Level(i, v) => engine.layer_levels[*i] = MorphParameter::new(*v),
            }
            next += 1;
        }
        let end = scenario
            .steps
            .get(next)
            .map_or(scenario.frames, |s| s.frame.min(scenario.frames));
        engine.process_block(&mut left[pos..end], &mut right[pos..end]);
        pos = end;
    }
    let mut events = Vec::new();
    for (channel, x) in [&left, &right].into_iter().enumerate() {
        for f in detect::analyze(x) {
            let last = scenario.steps.iter().rev().find(|s| s.frame <= f.frame + 1);
            events.push(Event {
                kind: f.kind,
                frame: f.frame,
                channel: channel as u8,
                size: f.size,
                after: last
                    .filter(|s| f.frame.saturating_sub(s.frame) <= NEAR)
                    .map_or("steady", |s| s.label),
            });
        }
    }
    events.sort_by_key(|e| (e.frame, e.channel));
    Report {
        scenario: scenario.name,
        events,
        peak: left.iter().chain(&right).fold(0.0, |m, x| m.max(x.abs())),
        would_clip: engine.master_bus.clamped_frames - clipped_before,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenarios_are_sorted_and_inside_their_length() {
        let all = scenarios(48_000.0, 2);
        assert_eq!(
            all.iter().map(|s| s.name).collect::<Vec<_>>(),
            ["chords", "pedal", "steal", "retrigger", "program", "params"]
        );
        assert_eq!(scenarios(48_000.0, 1).len(), 5, "no program change");
        for s in &all {
            assert!(s.steps.windows(2).all(|w| w[0].frame <= w[1].frame));
            assert!(s.steps.iter().all(|x| x.frame < s.frames), "{}", s.name);
        }
    }
}
