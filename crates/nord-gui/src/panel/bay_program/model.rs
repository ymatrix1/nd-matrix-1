//! Plain enums of the Program area: display views, OLED screens, menus, support levels.
//!
//! No egui here, so the state machines in the sibling files are testable without a frame.

use nord_core::morph::MorphSource;

/// PROG VIEW: the four display modes (manual p.42).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProgView {
    /// Program name and number large, parameter hints below.
    #[default]
    Name,
    /// Small name plus the selection of each focused Layer.
    Layers,
    /// Complete Program configuration.
    Full,
    /// All eight Programs of the current Page.
    Page,
}

/// LIST view sort mode (manual p.41): Num, Abc, Cat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListMode {
    #[default]
    Num,
    Abc,
    Cat,
}

/// Keyboard Sync of the Master Clock (manual p.40).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KbsMode {
    #[default]
    Off,
    On,
    Soft,
}

/// Preset Library section (manual p.41-42).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetKind {
    Organ,
    Piano,
    Synth,
}

/// The eight menus behind Shift+Program 1..8 (manual p.44, p.57-63).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuId {
    System,
    Sound,
    Organize,
    AuxKb,
    Output,
    Pedal,
    Midi,
    Extern,
}

/// What the OLED shows. Screens with soft buttons turn Program buttons 1-4 into soft buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    /// Program name and number in the current PROG VIEW mode.
    #[default]
    Home,
    /// LIST view of the program catalog (Shift+dial).
    List,
    /// A menu page (`ProgramUi::menu` holds the page, focus and values).
    Menu(MenuId),
    /// STORE PROGRAM TO: choose the location.
    StoreTo,
    /// STORE PROGRAM AS: naming with ABC / Cat / Del / Ins.
    StoreAs,
    /// The program list `Import into A:11` (Program dial, `import.rs`).
    Import,
    /// Keyboard Split screen (hold SPLIT ON/SET).
    Split,
    /// Master Clock tempo and KBS page.
    Clock,
    /// Transposition value (hold TRANSP).
    Transpose,
    /// Preset Library browser; `single` loads one Layer (Shift+Piano/Synth).
    Preset { kind: PresetKind, single: bool },
    /// UNDO confirmation.
    Undo,
    /// LAYER INIT choice.
    LayerInit,
    /// MON/COPY choice.
    Copy,
    /// PASTE / SWAP choice.
    Paste,
    /// Morph source being viewed or assigned.
    Morph(MorphSource),
    /// NUM PAD digit entry.
    NumPad,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_display_starts_on_the_home_screen() {
        assert_eq!(Screen::default(), Screen::Home);
        assert_eq!(ProgView::default(), ProgView::Name);
    }
}
