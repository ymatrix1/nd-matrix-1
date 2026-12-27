//! Seeded MIDI scripts and block plans. Times are in seconds so every host rate hears the same
//! performance.

use nord_core::midi::{cc, MidiEvent};

/// Small deterministic generator (xorshift64*), so a seed reproduces a run on any platform.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.next_u64() % (hi - lo + 1)
    }
}

/// One step of a script.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Midi(MidiEvent),
    /// Load the second program of the run into the sounding engine.
    ProgramChange,
}

/// The time at which every key is up and the pedal released, in seconds.
pub const RELEASE_S: f64 = 4.0;
/// Length of a render in seconds: [`RELEASE_S`] plus a tail that must die away.
pub const TOTAL_S: f64 = 9.0;
/// Pitch bend at rest.
const BEND_CENTRE: u16 = 8_192;
/// Time of the program change, in seconds.
pub const CHANGE_S: f64 = 2.4;

fn on(note: u8, velocity: u8) -> Action {
    Action::Midi(MidiEvent::NoteOn {
        channel: 0,
        note,
        velocity,
    })
}

fn off(note: u8) -> Action {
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

/// 14 bit pitch bend, centre 8192.
fn bend(value: u16) -> Action {
    Action::Midi(MidiEvent::PitchBend { channel: 0, value })
}

/// The script of `seed`, sorted by time. Every key pressed is released by [`RELEASE_S`], the
/// sustain pedal ends up and bend, wheel and aftertouch return to rest.
pub fn script(seed: u64) -> Vec<(f64, Action)> {
    let mut rng = Rng::new(seed);
    let mut ev: Vec<(f64, Action)> = Vec::new();
    let ms = |rng: &mut Rng, lo, hi| rng.range(lo, hi) as f64 / 1000.0;
    // Opening chord over the keyboard, held across the fast repeats.
    for note in [36, 48, 55, 64, 72, 84] {
        let v = rng.range(40, 127) as u8;
        ev.push((0.0, on(note, v)));
        ev.push((1.2 + ms(&mut rng, 0, 300), off(note)));
    }
    // Fast repeats of one key, faster than any release.
    let key = rng.range(48, 76) as u8;
    let mut t = 0.3;
    while t < 1.0 {
        ev.push((t, on(key, rng.range(1, 127) as u8)));
        ev.push((t + ms(&mut rng, 1, 20), off(key)));
        t += ms(&mut rng, 22, 45);
    }
    // Sustain pedal down, a flurry of random keys, then a fast re-pedal.
    ev.push((0.9, control(cc::SUSTAIN_PEDAL, 127)));
    ev.push((1.9, control(cc::SUSTAIN_PEDAL, 0)));
    ev.push((1.93, control(cc::SUSTAIN_PEDAL, 127)));
    let mut t = 1.0;
    while t < RELEASE_S - 0.3 {
        let note = rng.range(24, 103) as u8;
        ev.push((t, on(note, rng.range(1, 127) as u8)));
        let held = ms(&mut rng, 5, 600);
        ev.push(((t + held).min(RELEASE_S - 0.05), off(note)));
        t += ms(&mut rng, 30, 160);
    }
    // Pitch bend, mod wheel and aftertouch moves, and one program change while notes sound.
    let mut t = 0.5;
    while t < RELEASE_S - 0.2 {
        ev.push((t, bend(rng.range(0, 16_383) as u16)));
        ev.push((t + 0.01, control(cc::MOD_WHEEL, rng.range(0, 127) as u8)));
        ev.push((
            t + 0.02,
            Action::Midi(MidiEvent::ChannelAftertouch {
                channel: 0,
                pressure: rng.range(0, 127) as u8,
            }),
        ));
        t += ms(&mut rng, 60, 250);
    }
    ev.push((CHANGE_S, Action::ProgramChange));
    ev.push((RELEASE_S - 0.02, bend(BEND_CENTRE)));
    ev.push((RELEASE_S - 0.02, control(cc::MOD_WHEEL, 0)));
    ev.push((
        RELEASE_S - 0.02,
        Action::Midi(MidiEvent::ChannelAftertouch {
            channel: 0,
            pressure: 0,
        }),
    ));
    ev.push((RELEASE_S, control(cc::SUSTAIN_PEDAL, 0)));
    ev.sort_by(|a, b| a.0.total_cmp(&b.0));
    ev
}

/// `script` without the steps of the named kinds (`bend`, `wheel`, `aftertouch`, `pedal`,
/// `change`), to attribute a finding to a control.
pub fn without(script: Vec<(f64, Action)>, kinds: &[String]) -> Result<Vec<(f64, Action)>, String> {
    const KINDS: [&str; 5] = ["bend", "wheel", "aftertouch", "pedal", "change"];
    if let Some(k) = kinds.iter().find(|k| !KINDS.contains(&k.as_str())) {
        return Err(format!("unknown control '{k}', expected one of {KINDS:?}"));
    }
    let kind_of = |a: &Action| match a {
        Action::ProgramChange => "change",
        Action::Midi(MidiEvent::PitchBend { .. }) => "bend",
        Action::Midi(MidiEvent::ChannelAftertouch { .. }) => "aftertouch",
        Action::Midi(MidiEvent::ControlChange { controller, .. }) => match *controller {
            cc::MOD_WHEEL => "wheel",
            _ => "pedal",
        },
        Action::Midi(_) => "note",
    };
    Ok(script
        .into_iter()
        .filter(|(_, a)| !kinds.iter().any(|k| k == kind_of(a)))
        .collect())
}

/// How a render is cut into `process_block` calls (events still split a block at their frame).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocks {
    Fixed(usize),
    /// Random lengths in `1..=1024` from this seed.
    Irregular(u64),
}

impl Blocks {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "irregular" => Ok(Self::Irregular(1)),
            n => match n.parse() {
                Ok(n) if n > 0 => Ok(Self::Fixed(n)),
                _ => Err(format!("bad block size '{n}'")),
            },
        }
    }

    pub fn name(self) -> String {
        match self {
            Self::Fixed(n) => n.to_string(),
            Self::Irregular(_) => "irregular".into(),
        }
    }

    /// The block boundaries of a render of `frames` frames (ascending, ending at `frames`).
    pub fn boundaries(self, frames: usize) -> Vec<usize> {
        let mut rng = match self {
            Self::Irregular(seed) => Rng::new(seed),
            Self::Fixed(_) => Rng::new(0),
        };
        let mut at = 0;
        let mut out = Vec::new();
        while at < frames {
            at += match self {
                Self::Fixed(n) => n,
                Self::Irregular(_) => rng.range(1, 1024) as usize,
            };
            out.push(at.min(frames));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_reproduces_the_script_and_another_differs() {
        assert_eq!(script(7), script(7));
        assert_ne!(script(7), script(8));
    }

    #[test]
    fn every_key_and_the_pedal_are_released_by_the_release_time() {
        for seed in 0..50 {
            let mut down = [0i32; 128];
            let (mut pedal, mut changes) = (0, 0);
            for (t, a) in script(seed) {
                assert!(t <= RELEASE_S, "{t}");
                match a {
                    Action::Midi(MidiEvent::NoteOn { note, .. }) => down[note as usize] += 1,
                    Action::Midi(MidiEvent::NoteOff { note, .. }) => down[note as usize] = 0,
                    Action::Midi(MidiEvent::ControlChange {
                        controller, value, ..
                    }) if controller == cc::SUSTAIN_PEDAL => pedal = value,
                    Action::ProgramChange => changes += 1,
                    _ => {}
                }
            }
            assert_eq!(down, [0; 128], "seed {seed}");
            assert_eq!((pedal, changes), (0, 1), "seed {seed}");
        }
    }

    #[test]
    fn without_drops_only_the_named_controls() {
        let all = script(3);
        let kept = without(all.clone(), &["wheel".into(), "change".into()]).unwrap();
        assert!(kept.len() < all.len());
        assert!(!kept.iter().any(|(_, a)| *a == Action::ProgramChange));
        let pedal = |v: &[(f64, Action)]| {
            let is = |a: &Action| matches!(a, Action::Midi(MidiEvent::ControlChange { controller, .. }) if *controller == cc::SUSTAIN_PEDAL);
            v.iter().filter(|(_, a)| is(a)).count()
        };
        assert_eq!(pedal(&kept), pedal(&all));
        assert_eq!(without(all.clone(), &[]).unwrap(), all);
        assert!(without(all, &["whel".into()]).is_err());
    }

    #[test]
    fn block_plans_cover_the_render_exactly() {
        for plan in [Blocks::Fixed(32), Blocks::Irregular(3)] {
            let b = plan.boundaries(5_000);
            assert_eq!(b.last(), Some(&5_000));
            assert!(b.windows(2).all(|w| w[0] < w[1] && w[1] - w[0] <= 1024));
        }
        assert_eq!(Blocks::Fixed(64).boundaries(130), [64, 128, 130]);
        assert_eq!(Blocks::parse("512"), Ok(Blocks::Fixed(512)));
        assert!(Blocks::parse("0").is_err() && Blocks::parse("x").is_err());
    }
}
