//! The firmware's own OLED messages and the transient toast / confirm mechanism on the Program
//! OLED.
//!
//! Every string is checked against `bank0_CODE.bin` (OS v1.66, local-only under
//! `target/fw_unpacked/`, never committed) by `tools/tests/test_ns4_oled_strings.py::
//! test_message_strings_are_in_the_firmware`; the offsets below are file offsets. Time comes from
//! `ProgramUi::now_ms` (the frame clock the app injects through `begin_frame`), so tests drive the
//! toast lifetime by passing a time instead of sleeping.

use crate::panel::ui_state::ProgramUi;

/// The argument the firmware passes for `%c` in `%c Memory Protected`: the code-point `0x89`.
///
/// VERIFIED: `mov r3, #0x89` before `bl 0xC0257AD4` at `0xC003D32C` (Swap, string `0xC02837FC`) and
/// `0xC003D344` (Paste, string `0xC0283790`), `python tools/arm_xref.py dis bank0_CODE.bin
/// 0xC003D2E0 0xC003D360`. It is a glyph of the panel's own OLED font (a symbol preceding the
/// words, ASSUMED to be a padlock from context); the emulator font has no such glyph, so the
/// glyph is left out and only `Memory Protected` is drawn.
#[allow(dead_code)] // documents the decoded argument; no glyph is drawn
pub const MEMORY_PROTECTED_GLYPH: u8 = 0x89;

/// A message the firmware shows on the Program OLED.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FwMessage {
    /// A program refers to a piano model the library does not hold.
    PianoNotFound,
    /// A program refers to a sample the library does not hold.
    SampleNotFound,
    /// A background load is running.
    PleaseWait,
    /// Layer / FX / Morph / Program pasted.
    Pasted,
    /// Layers swapped.
    Swapped,
    /// Paste with an empty clipboard.
    NothingToPaste,
    /// Swap with an empty clipboard.
    NothingToSwapWith,
    /// Confirmation prompt of a destructive action.
    AreYouSure,
    /// First line of the Paste refusal under Memory Protect.
    UnableToPaste,
    /// A store / organize / paste blocked by Memory Protect (`%c Memory Protected`).
    MemoryProtected,
}

impl FwMessage {
    /// The text as drawn (without the `%c` glyph, see [`MEMORY_PROTECTED_GLYPH`]).
    pub const fn text(self) -> &'static str {
        match self {
            Self::PianoNotFound => "Piano not found",
            Self::SampleNotFound => "Sample not found",
            Self::PleaseWait => "Please wait...",
            Self::Pasted => "Pasted",
            Self::Swapped => "Swapped",
            Self::NothingToPaste => "Nothing to Paste",
            Self::NothingToSwapWith => "Nothing to Swap with",
            Self::AreYouSure => "Are you sure?",
            Self::UnableToPaste => "Unable to Paste",
            Self::MemoryProtected => "Memory Protected",
        }
    }
    /// File offset of the string in `bank0_CODE.bin`. For `MemoryProtected` it is the offset of
    /// `%c Memory Protected`, whose text starts 3 bytes later.
    ///
    /// VERIFIED: `test_message_strings_are_in_the_firmware` reads each string at its offset.
    pub const fn offset(self) -> usize {
        match self {
            Self::PianoNotFound => 0x2CA180,
            Self::SampleNotFound => 0x2CA198,
            Self::PleaseWait => 0x2C75D0,
            Self::Pasted => 0x283758,
            Self::Swapped => 0x283760,
            Self::NothingToPaste => 0x28377D,
            Self::NothingToSwapWith => 0x2837E5,
            Self::AreYouSure => 0x2C0E38,
            Self::UnableToPaste => 0x283790,
            Self::MemoryProtected => 0x2837A0,
        }
    }

    /// Every message, for the tests.
    pub const ALL: [FwMessage; 10] = [
        Self::PianoNotFound,
        Self::SampleNotFound,
        Self::PleaseWait,
        Self::Pasted,
        Self::Swapped,
        Self::NothingToPaste,
        Self::NothingToSwapWith,
        Self::AreYouSure,
        Self::UnableToPaste,
        Self::MemoryProtected,
    ];
}

/// A destructive action that asks `Are you sure?` before it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    /// System menu, Reset all settings (`0x2C0E08`, followed by `Are you sure?` at `0x2C0E38`).
    ResetAllSettings,
}

impl ProgramUi {
    /// Shows a firmware message for [`TOAST_MS`].
    pub fn show(&mut self, m: FwMessage) {
        self.set_message(m.text());
    }

    /// Shows `Please wait...` unless another message is up.
    pub fn show_wait(&mut self) {
        let busy = self
            .message
            .as_ref()
            .is_some_and(|(t, _)| t != FwMessage::PleaseWait.text());
        if !busy {
            self.show(FwMessage::PleaseWait);
        }
    }

    /// Takes `Please wait...` down (the load finished); other messages stay.
    pub fn clear_wait(&mut self) {
        if self
            .message
            .as_ref()
            .is_some_and(|(t, _)| t == FwMessage::PleaseWait.text())
        {
            self.message = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_the_firmware_strings() {
        let t: Vec<_> = FwMessage::ALL.iter().map(|m| m.text()).collect();
        assert!(t.contains(&"Piano not found") && t.contains(&"Sample not found"));
        assert!(t.contains(&"Please wait...") && t.contains(&"Nothing to Swap with"));
        assert!(t.contains(&"Are you sure?") && t.contains(&"Unable to Paste"));
        assert_eq!(MEMORY_PROTECTED_GLYPH, 0x89);
    }

    #[test]
    fn wait_does_not_hide_other_messages_and_clears_only_itself() {
        let mut u = ProgramUi::default();
        u.show_wait();
        assert_eq!(u.message.as_ref().unwrap().0, "Please wait...");
        u.clear_wait();
        assert!(u.message.is_none());
        u.show(FwMessage::PianoNotFound);
        u.show_wait();
        assert_eq!(u.message.as_ref().unwrap().0, "Piano not found");
        u.clear_wait();
        assert!(u.message.is_some(), "another message stays");
    }
}
