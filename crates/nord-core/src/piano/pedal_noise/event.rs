//! One pedal movement: what it sends to the body, the felt and the strings over time.

use super::bank::{BODY_MODES, MODES};
use super::noise::Rng;
use super::voicing::Voicing;

/// The four mechanical events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    DamperDown,
    DamperUp,
    SoftShift,
    Sostenuto,
}

pub(super) const KINDS: [Kind; 4] = [
    Kind::DamperDown,
    Kind::DamperUp,
    Kind::SoftShift,
    Kind::Sostenuto,
];

/// ASSUMED response to the foot and variation: knock force of the slowest movement, how much a
/// slow one stretches every time, and the click decay. The `gain_jitter` arguments in
/// [`Event::start`] (1.5 to 3 dB) and the rustle's speed range (half to full) are ASSUMED too,
/// chosen so that repeated presses differ without sounding like other events.
const MIN_FORCE: f32 = 0.25;
const SLOW_STRETCH: f32 = 1.6;
const CLICK_TAU_S: f32 = 0.0012;

/// Character of one kind of event.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shape {
    /// Contact time of the knock at full speed, seconds.
    pub(super) contact_s: f32,
    /// Knock amplitude.
    pub(super) knock: f32,
    /// When the knock lands: the pedal or damper reaching the end of its travel.
    pub(super) knock_delay_s: f32,
    /// Felt rustle: amplitude, rise time and decay time constant.
    pub(super) rustle: f32,
    pub(super) rustle_rise_s: f32,
    /// Time the rustle stays at full level before it decays.
    pub(super) rustle_hold_s: f32,
    pub(super) rustle_tau_s: f32,
    /// Wood / metal stop click amplitude.
    pub(super) click: f32,
    /// Excitation of the freed (or damped) strings.
    pub(super) strings: f32,
}

/// ASSUMED character of each event, hand-set. Guides: the action's noise ends near 2 kHz
/// (Askenfelt 1993); measured sample libraries put pedal down a few dB above pedal up and lower
/// in frequency (values quoted in `docs/research/piano-pedal-noise-synthesis.md` from two MIT
/// projects); down starts with the dampers leaving the strings (rustle first, knock at the end of
/// travel), up ends with them landing (knock, then a short felt brush).
pub(super) const fn shape(kind: Kind) -> Shape {
    match kind {
        Kind::DamperDown => Shape {
            contact_s: 0.0060,
            knock: 1.0,
            knock_delay_s: 0.028,
            rustle: 0.34,
            rustle_rise_s: 0.022,
            rustle_hold_s: 0.0,
            rustle_tau_s: 0.070,
            click: 0.10,
            strings: 1.0,
        },
        Kind::DamperUp => Shape {
            contact_s: 0.0040,
            knock: 0.70,
            knock_delay_s: 0.020,
            rustle: 0.26,
            rustle_rise_s: 0.006,
            rustle_hold_s: 0.0,
            rustle_tau_s: 0.028,
            click: 0.14,
            strings: 0.0,
        },
        Kind::SoftShift => Shape {
            contact_s: 0.0050,
            knock: 0.40,
            knock_delay_s: 0.015,
            rustle: 0.18,
            rustle_rise_s: 0.012,
            rustle_hold_s: 0.0,
            rustle_tau_s: 0.035,
            click: 0.04,
            strings: 0.0,
        },
        Kind::Sostenuto => Shape {
            contact_s: 0.0025,
            knock: 0.35,
            knock_delay_s: 0.012,
            rustle: 0.10,
            rustle_rise_s: 0.004,
            rustle_hold_s: 0.0,
            rustle_tau_s: 0.018,
            click: 0.12,
            strings: 0.0,
        },
    }
}

/// What one event contributes to one sample.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Feed {
    pub rustle: f32,
    pub click: f32,
    pub strings: f32,
}

/// State of one event kind; a new movement of the same kind restarts it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Event {
    kind: Kind,
    age: u32,
    end: u32,
    knock_at: u32,
    pulse_len: u32,
    pulse_amp: f32,
    mode_gain: [f32; MODES],
    rustle_amp: f32,
    rise: f32,
    hold: f32,
    tau: f32,
    click_amp: f32,
    click_tau: f32,
    strings_amp: f32,
}

impl Event {
    pub(super) fn idle(kind: Kind) -> Self {
        Self {
            kind,
            age: 0,
            end: 0,
            knock_at: 0,
            pulse_len: 1,
            pulse_amp: 0.0,
            mode_gain: [0.0; MODES],
            rustle_amp: 0.0,
            rise: 1.0,
            hold: 0.0,
            tau: 1.0,
            click_amp: 0.0,
            click_tau: 1.0,
            strings_amp: 0.0,
        }
    }

    /// Starts the event. `speed` is `0..=1`: a fast foot shortens the contact (brighter), lands
    /// harder and sooner; a slow one brushes longer. `rng` varies every press.
    pub(super) fn start(&mut self, speed: f32, sample_rate: f32, rng: &mut Rng, voicing: Voicing) {
        let s = voicing.shape(self.kind);
        let speed = speed.clamp(0.0, 1.0);
        let force = MIN_FORCE + (1.0 - MIN_FORCE) * speed;
        let stretch = 1.0 + SLOW_STRETCH * (1.0 - speed);
        let frames = |secs: f32| ((secs * sample_rate) as u32).max(1);
        let column = self.kind as usize;

        self.age = 0;
        self.knock_at = frames(s.knock_delay_s * stretch * rng.gain_jitter(1.5));
        self.pulse_len = frames(s.contact_s * stretch * rng.gain_jitter(2.0)).max(2);
        self.pulse_amp = s.knock * force * rng.gain_jitter(1.5);
        for (g, spec) in self.mode_gain.iter_mut().zip(BODY_MODES) {
            *g = spec.gain[column] * rng.gain_jitter(3.0);
        }
        self.rustle_amp = s.rustle * (0.5 + 0.5 * speed) * rng.gain_jitter(2.0);
        self.rise = s.rustle_rise_s * stretch * sample_rate;
        self.hold = s.rustle_hold_s * stretch * sample_rate;
        self.tau = s.rustle_tau_s * stretch * rng.gain_jitter(2.0) * sample_rate;
        self.click_amp = s.click * speed * speed * rng.gain_jitter(3.0);
        self.click_tau = CLICK_TAU_S * sample_rate;
        self.strings_amp = s.strings * force;
        let tail = (self.rise + self.hold + 9.0 * self.tau) as u32;
        self.end = (self.knock_at + self.pulse_len + frames(0.012)).max(tail);
    }

    pub(super) fn active(&self) -> bool {
        self.age < self.end
    }

    /// Adds the knock into `force` and returns the rest of this sample's excitation.
    #[inline]
    pub(super) fn step(&mut self, force: &mut [f32; MODES]) -> Feed {
        if !self.active() {
            return Feed::default();
        }
        let t = self.age;
        self.age += 1;

        if let Some(into) = t.checked_sub(self.knock_at).filter(|&i| i < self.pulse_len) {
            // Unit-area raised cosine (contact force of a felted part hitting a stop).
            let x = (into as f32 + 0.5) / self.pulse_len as f32;
            let pulse = (1.0 - (std::f32::consts::TAU * x).cos()) / self.pulse_len as f32;
            for (f, g) in force.iter_mut().zip(self.mode_gain) {
                *f += pulse * g * self.pulse_amp;
            }
        }

        let tf = t as f32;
        let env = if tf < self.rise {
            tf / self.rise
        } else {
            (-(tf - self.rise - self.hold).max(0.0) / self.tau).exp()
        };
        let click = match t.checked_sub(self.knock_at) {
            Some(i) => self.click_amp * (-(i as f32) / self.click_tau).exp(),
            None => 0.0,
        };
        Feed {
            rustle: self.rustle_amp * env,
            click,
            strings: self.strings_amp * env,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(kind: Kind, speed: f32, seed: u32) -> (usize, f32) {
        let mut e = Event::idle(kind);
        e.start(speed, 48_000.0, &mut Rng::new(seed), Voicing::Default);
        let (mut first, mut area, mut n) = (None, 0.0, 0);
        while e.active() {
            let mut force = [0.0; MODES];
            e.step(&mut force);
            if force[3] > 0.0 {
                first.get_or_insert(n);
                area += force[3];
            }
            n += 1;
        }
        (first.unwrap(), area)
    }

    #[test]
    fn slow_pedal_lands_later_and_softer() {
        let fast = run(Kind::DamperDown, 1.0, 3);
        let slow = run(Kind::DamperDown, 0.1, 3);
        assert!(slow.0 > fast.0);
        assert!(slow.1 < fast.1);
    }

    #[test]
    fn each_press_differs_but_a_seed_repeats() {
        assert_eq!(run(Kind::DamperUp, 0.8, 5), run(Kind::DamperUp, 0.8, 5));
        assert_ne!(run(Kind::DamperUp, 0.8, 5), run(Kind::DamperUp, 0.8, 6));
    }

    #[test]
    fn only_pedal_down_excites_the_strings() {
        for kind in KINDS {
            let s = shape(kind).strings;
            assert_eq!(s > 0.0, kind == Kind::DamperDown);
        }
    }
}
