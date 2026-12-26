//! Pages of the Synth display (manual p.27-38) and what the three dials do on each.
//!
//! The red-framed function buttons choose the page; the three dials under the display edit the
//! page's parameters. `SynthUi::open` is the page state machine, [`dial_defs`] the dial table.

/// What the Synth OLED currently shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SynthPage {
    /// Waveform select: TYPE / CAT / WAVE dials (SAMPLES mode: BRIGHT / CAT / SAMPLE). Default view.
    #[default]
    Waveform,
    /// Filter type: TYPE / KBD TRK / DRIVE.
    FilterType,
    /// Oscillator envelope: ATTACK / DECAY / RELEASE.
    EnvOsc,
    /// Filter envelope.
    EnvFilter,
    /// Amp envelope.
    EnvAmp,
    /// LFO waveform select.
    LfoWave,
    /// Arpeggiator MENU page `1..=5` (manual p.36).
    Arp(u8),
    /// Vibrato MENU: RATE / AMOUNT / DLY TIME.
    Vibrato,
    /// PITCH/SMP: PITCH / FINE (and the Sample options in SAMPLES mode).
    PitchSmp,
    /// Extern mode: Program and Parameter changes on external gear (manual p.46).
    Extern,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_waveform_page_is_the_default() {
        assert_eq!(SynthPage::default(), SynthPage::Waveform);
    }
}
