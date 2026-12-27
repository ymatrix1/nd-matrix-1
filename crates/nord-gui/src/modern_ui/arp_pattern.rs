//! The arpeggiator / gate pattern of one Synth layer as the Arp / Gate tab shows it: the PRESET
//! dial, the step grid and the edits they send (manual p.36-37).
//!
//! The rules mirror the engine (`nord_core::synth::pattern`): the dial reads `0` while the custom
//! pattern plays, a gate edit on a preset first copies that preset into the custom pattern, and
//! choosing a preset keeps the custom pattern for dial `0`.

use crate::audio::{PatternParam, SynthParam};
use nord_core::cbin::SynthLayerDecoded;
use nord_core::synth::{CustomPattern, PatternPan, PATTERN_PRESETS, PATTERN_PRESET_MAX};

/// Pattern state of one layer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArpPattern {
    /// Selected preset `0..=28`; `0` plays the custom pattern.
    pub preset: u8,
    /// The custom pattern plays although a preset is selected (the preset was edited).
    pub edited: bool,
    pub custom: CustomPattern,
}

impl ArpPattern {
    /// What a loaded program stores: its own pattern words on dial `0`, or the default grid.
    pub fn from_decoded(l: &SynthLayerDecoded) -> Self {
        let p = &l.pattern;
        let custom = if p.is_stored() {
            p.to_custom_pattern()
        } else {
            CustomPattern::default()
        };
        Self {
            custom,
            ..Self::default()
        }
    }

    /// A layer of a loaded preset: its stored pattern on dial `0`. A layer without one keeps what
    /// it had, as the engine does.
    pub fn load(&mut self, l: &SynthLayerDecoded) {
        if l.pattern.is_stored() {
            *self = Self::from_decoded(l);
        }
    }

    /// The preset dial readout: `0` for the custom (or edited) pattern.
    pub fn dial_value(&self) -> u8 {
        if self.edited {
            0
        } else {
            self.preset.min(PATTERN_PRESET_MAX)
        }
    }

    /// The steps that play.
    pub fn shown(&self) -> CustomPattern {
        match self.dial_value() {
            0 => self.custom,
            n => CustomPattern::from_preset(&PATTERN_PRESETS[usize::from(n)]),
        }
    }

    /// Cell text of step `i`: the hardware's gate codes `E q Q .`, or the eighths of a step for a
    /// length only the host or the classic edit path can set.
    pub fn step_code(&self, i: usize) -> String {
        let p = self.shown();
        match (p.gate[i], p.tie[i]) {
            (0, _) => ".".into(),
            (_, true) => "Q".into(),
            (4, _) => "E".into(),
            (8, _) => "q".into(),
            (n, _) => n.to_string(),
        }
    }

    /// Turns the preset dial by `delta`; returns the edits to send, none at either end.
    pub fn turn_preset(&mut self, delta: i32) -> Vec<SynthParam> {
        let now = self.dial_value();
        let next = (i32::from(now) + delta).clamp(0, i32::from(PATTERN_PRESET_MAX)) as u8;
        if next == now {
            return Vec::new();
        }
        self.preset = next;
        self.edited = false;
        vec![
            SynthParam::PatternPreset(next),
            SynthParam::Pattern(PatternParam::Custom(false)),
            SynthParam::PatternOn(true),
        ]
    }

    /// Advances step `i` through `E` -> `q` -> `Q` -> `.` and returns the edits to send. Steps past
    /// the pattern length are not part of the pattern and do nothing.
    pub fn cycle_step(&mut self, i: usize) -> Vec<SynthParam> {
        let mut grid = self.shown();
        if i >= usize::from(grid.len) {
            return Vec::new();
        }
        let from_preset = self.dial_value() > 0;
        let (gate, tie) = match (grid.gate[i], grid.tie[i]) {
            (4, false) => (8, false),
            (8, false) => (8, true),
            (_, true) => (0, false),
            _ => (4, false),
        };
        grid.gate[i] = gate;
        grid.tie[i] = tie;
        let step = i as u8;
        self.commit(
            grid,
            from_preset,
            [
                PatternParam::Gate {
                    step,
                    eighths: gate,
                },
                PatternParam::Tie { step, on: tie },
            ],
        )
    }

    /// Sets the pattern length, `2..=16` (ARP page 2).
    pub fn set_len(&mut self, len: u8) -> Vec<SynthParam> {
        let mut grid = self.shown();
        let len = len.clamp(2, grid.gate.len() as u8);
        if len == grid.len {
            return Vec::new();
        }
        let from_preset = self.dial_value() > 0;
        grid.len = len;
        self.commit(grid, from_preset, [PatternParam::Len(len)])
    }

    /// Turns the accent of step `i` on or off (ARP page 4).
    pub fn toggle_accent(&mut self, i: usize) -> Vec<SynthParam> {
        let mut grid = self.shown();
        if i >= usize::from(grid.len) {
            return Vec::new();
        }
        let from_preset = self.dial_value() > 0;
        grid.accent[i] = !grid.accent[i];
        let on = grid.accent[i];
        self.commit(
            grid,
            from_preset,
            [PatternParam::Accent { step: i as u8, on }],
        )
    }

    /// Moves step `i` Left -> Center -> Right (ARP page 5).
    pub fn cycle_pan(&mut self, i: usize) -> Vec<SynthParam> {
        let mut grid = self.shown();
        if i >= usize::from(grid.len) {
            return Vec::new();
        }
        let from_preset = self.dial_value() > 0;
        grid.pan[i] = match grid.pan[i] {
            PatternPan::Left => PatternPan::Center,
            PatternPan::Center => PatternPan::Right,
            PatternPan::Right => PatternPan::Left,
        };
        let pan = grid.pan[i];
        self.commit(
            grid,
            from_preset,
            [PatternParam::Pan { step: i as u8, pan }],
        )
    }

    /// Stores an edited `grid` as the custom pattern and returns the writes: `changed`, or the
    /// whole pattern when it was copied from a preset.
    fn commit<const N: usize>(
        &mut self,
        grid: CustomPattern,
        from_preset: bool,
        changed: [PatternParam; N],
    ) -> Vec<SynthParam> {
        self.custom = grid;
        self.edited |= from_preset;

        let p = SynthParam::Pattern;
        let mut out = Vec::new();
        if self.edited {
            // First, so the writes below do not copy the preset over themselves.
            out.push(p(PatternParam::Custom(true)));
        }
        if from_preset {
            // The host holds its own step values: send the whole copied preset.
            out.push(p(PatternParam::Len(grid.len)));
            for (k, step) in (0u8..).zip(0..grid.gate.len()) {
                out.push(p(PatternParam::Gate {
                    step: k,
                    eighths: grid.gate[step],
                }));
                out.push(p(PatternParam::Tie {
                    step: k,
                    on: grid.tie[step],
                }));
                out.push(p(PatternParam::Accent {
                    step: k,
                    on: grid.accent[step],
                }));
                out.push(p(PatternParam::Pan {
                    step: k,
                    pan: grid.pan[step],
                }));
            }
        } else {
            out.extend(changed.map(p));
        }
        out.push(SynthParam::PatternOn(true));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::synth::SynthLayer;

    fn apply(l: &mut SynthLayer, params: Vec<SynthParam>) {
        for p in params {
            p.apply(l);
        }
    }

    #[test]
    fn the_dial_reads_zero_after_a_preset_is_edited_and_the_engine_agrees() {
        let mut view = ArpPattern::default();
        let mut layer = SynthLayer::new(48_000.0);
        apply(&mut layer, view.turn_preset(10));
        assert_eq!((view.dial_value(), layer.pattern_dial_value()), (10, 10));
        assert!(view.step_code(0) == "Q", "preset 10 starts tied");

        apply(&mut layer, view.cycle_step(1));
        assert_eq!((view.dial_value(), layer.pattern_dial_value()), (0, 0));
        assert_eq!(layer.perf.custom, view.custom);
        assert!(layer.perf.custom.tie[0], "the preset's ties are copied");
    }

    #[test]
    fn a_step_cycles_through_the_gate_codes() {
        let mut view = ArpPattern::default();
        let mut layer = SynthLayer::new(48_000.0);
        let mut seen = vec![view.step_code(2)];
        for _ in 0..4 {
            apply(&mut layer, view.cycle_step(2));
            seen.push(view.step_code(2));
            assert_eq!(layer.perf.custom, view.custom);
        }
        assert_eq!(seen, ["E", "q", "Q", ".", "E"]);
        assert!(!view.edited, "dial 0 needs no edited mark");
    }

    #[test]
    fn dial_zero_brings_the_custom_pattern_back_and_the_ends_send_nothing() {
        let mut view = ArpPattern::default();
        assert!(view.turn_preset(-1).is_empty());
        view.cycle_step(0);
        let custom = view.custom;
        view.turn_preset(5);
        assert_ne!(view.shown(), custom);
        view.turn_preset(-5);
        assert_eq!(view.shown(), custom);
        view.turn_preset(99);
        assert_eq!(view.dial_value(), PATTERN_PRESET_MAX);
        assert!(view.turn_preset(1).is_empty());
    }

    #[test]
    fn steps_past_the_length_are_inert_and_programs_load_on_dial_zero() {
        let mut view = ArpPattern::default();
        assert!(view.cycle_step(8).is_empty());
        let mut stored = SynthLayerDecoded::default();
        stored.pattern.enabled = true;
        stored.pattern.steps = 4;
        stored.pattern.gate = 0b11_00_10_01;
        let loaded = ArpPattern::from_decoded(&stored);
        assert_eq!(loaded.dial_value(), 0);
        assert_eq!(loaded.custom.len, 4);
        assert_eq!(
            (0..4).map(|i| loaded.step_code(i)).collect::<String>(),
            "qQE."
        );
    }

    #[test]
    fn length_accent_and_pan_edit_the_custom_pattern() {
        let mut p = ArpPattern::default();
        let len = p.shown().len;
        assert!(p.set_len(len).is_empty());
        assert!(!p.set_len(5).is_empty());
        assert_eq!(p.shown().len, 5);
        assert!(p.toggle_accent(5).is_empty(), "past the length");
        let edits = p.toggle_accent(1);
        assert!(edits.contains(&SynthParam::Pattern(PatternParam::Accent {
            step: 1,
            on: true
        })));
        p.cycle_pan(1);
        assert_eq!(p.shown().pan[1], PatternPan::Right);
    }

    #[test]
    fn an_edit_of_a_preset_sends_the_whole_copy() {
        let mut p = ArpPattern::default();
        p.turn_preset(3);
        let edits = p.toggle_accent(0);
        assert_eq!(p.dial_value(), 0);
        assert!(edits.len() > 16 * 4);
    }
}
