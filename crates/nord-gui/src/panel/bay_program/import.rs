//! The program list `Import into A:11`: the Program dial's browse list of the real unit.
//!
//! VERIFIED (ARM frames, research note s16.5 / s17.5): turning the Program dial on the home screen
//! opens an inverted bar with the list icon and `Import into A:11`, four rows `A:26 <empty>` (the
//! selected one lit, second row), soft buttons `Ok` (first slot) and `Cancel` (fourth slot) and a
//! blank display 1. The manual (OS v1.6x) does not describe importing, so what `Ok` does is
//! ASSUMED: it loads the chosen program into the edit buffer of the location in the title (the
//! location keeps its place; STORE writes it), `Cancel` closes the list.
//!
//! The dial opens the list only when [`ImportFlow::on_dial`] is set; by default the dial keeps
//! stepping the programs of the home screen (the manual's behaviour, p.42), and the list is also
//! reachable with [`ProgramUi::open_import`].

use super::store::ProgLoc;

/// State of the import list.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImportFlow {
    /// Location the lit row points at (the program to import).
    pub cursor: ProgLoc,
    /// The Program dial on the home screen opens the list (the measured behaviour of the unit).
    pub on_dial: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_starts_at_the_first_location() {
        let f = ImportFlow::default();
        assert_eq!((f.cursor.label().as_str(), f.on_dial), ("A:11", false));
    }
}
