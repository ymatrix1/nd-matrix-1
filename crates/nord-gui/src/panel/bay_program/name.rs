//! Program naming for STORE AS (manual p.42): ABC / Cat / Ins / Del soft buttons and the dial.

/// Longest program name in the UI editor.
///
/// EMPIRICAL (factory `.ns4b` RevK v1.66, checked by `tools/verify_gui_panel_provenance.py`):
/// max file stem lengths are `.ns4p` = 17, `.ns4n` = 17, `.ns4y` = 18, `.ns4o` = 16.
/// Raised from 16 to 18 so factory names are not truncated; the manual shows no limit, and the
/// ARM program store record field holds 24 bytes (23 characters + NUL,
/// `crates/nord-lle/src/program_store.rs`).
pub const MAX_NAME: usize = 18;

/// Program categories offered by the Cat soft button, full names in firmware order.
///
/// VERIFIED: the 26 `(full, short)` pairs of the category pointer table at `bank0_CODE.bin@0x2BF3C8`
/// (`0xC02BF3C8`, 8 bytes per category: full pointer, short pointer; a second list of the full names
/// sits at `@0x53E014`), checked by
/// `python tools/ns4_oled_strings.py pointers` (`tools/tests/test_ns4_oled_strings.py`); the getter
/// `0xC017B4C8(this, i, short)` indexes it as `table[2 i + short]`.
/// VERIFIED: the table is the name getter of the firmware's category list model (vtable
/// `0xC02D4238`, slot `0x30`), read by the LIST screen; the STORE `Cat:` caption is
/// `0xC014D4EC`. ASSUMED: that the STORE value shows this list (the value comes from a model
/// object `[this+8]` that was not resolved) and that a program's header `category_id` indexes it:
/// factory ids run `1..52`, so it does not (`docs/research/synth-wave-categories.md` s5, OQ26).
pub const CATEGORIES: [&str; 26] = [
    "Accordion/Harm",
    "Bass",
    "Brass Ensemble",
    "Brass Solo",
    "Choir",
    "Drums",
    "Effects",
    "Guitar/Plucked",
    "Mellotron",
    "Misc",
    "Orchestral",
    "Organ",
    "Percussion Tuned",
    "Piano",
    "Rhythmic",
    "Strings Analog",
    "Strings Ensemble",
    "Strings Solo",
    "Synth Bass",
    "Synth Classic",
    "Synth Lead",
    "Synth Pad",
    "Wind Ensemble",
    "Wind Solo",
    "User",
    "Undefined",
];

/// Category of a program that was never given one: the last entry, `Undefined`.
pub const UNDEFINED_CATEGORY: usize = CATEGORIES.len() - 1;

/// Cursor-based name editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameEditor {
    chars: Vec<char>,
    cursor: usize,
    /// ABC soft button is held: the dial picks the character at the cursor.
    pub abc_held: bool,
    /// Cat soft button is held: the dial picks the category.
    pub cat_held: bool,
    /// Index into [`CATEGORIES`].
    pub category: usize,
}

impl Default for NameEditor {
    fn default() -> Self {
        Self::new("")
    }
}

impl NameEditor {
    /// Editor for `name` (cut to [`MAX_NAME`]); the cursor starts on the first character.
    pub fn new(name: &str) -> Self {
        Self {
            chars: name.chars().take(MAX_NAME).collect(),
            cursor: 0,
            abc_held: false,
            cat_held: false,
            category: UNDEFINED_CATEGORY,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_table_ends_with_user_and_undefined() {
        assert_eq!(CATEGORIES.len(), 26);
        assert_eq!(&CATEGORIES[24..], ["User", "Undefined"]);
        assert_eq!(CATEGORIES[UNDEFINED_CATEGORY], "Undefined");
    }

    #[test]
    fn name_editor_keeps_18_char_factory_names_and_truncates_longer() {
        let exact = "Encoded Signals Ld";
        assert_eq!(exact.len(), MAX_NAME);
        assert_eq!(NameEditor::new(exact).chars.len(), MAX_NAME);
        assert_eq!(NameEditor::new("1234567890123456789").chars.len(), MAX_NAME);
    }
}
