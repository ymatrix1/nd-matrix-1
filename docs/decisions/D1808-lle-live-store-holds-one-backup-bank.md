### D1808. The live LLE program store holds one bank of the user's backup

- **Status:** proposed 2026-12-27
- **Decided by:** the task of the parent session (bean `ns4-lle6`); owner to confirm.
- **Context:** The live LLE backend booted its store template as it was. `nord_lle::program_store` can lay up to 73 programs, back to back from `A:11`; where the instrument stores a program's location is not decoded, so a record cannot be placed at a chosen slot.
- **Decision:** Fill the template with the whole bank of the saved `library_program` (slot k = location k). An unfilled or unusable location holds a copy of the wanted program named `Not in backup`. Select the wanted slot with a MIDI Program Change before the engine reports Running. Any failure boots the template unchanged.
- **Why:** A host Program Change k then picks location k of that bank, as the instrument's numbering does, without a reload. A bank (64) fits the 73 records.
- **Alternatives:** Only the wanted program (no program change); the first 73 programs of the backup (most banks unreachable); the wanted program rotated to slot 0 (Program Change numbers would not match locations).
- **Impact:** `crates/nord-plugin/src/lle_bridge/live_store.rs`, [lle-io](../specs/lle-io.md). Other banks show as `A:..` and need a new `initialize`; a recalled slot other than 0 adds 7,500 ARM ticks to start-up (about 9 s at the measured 28x). Feature `lle` only; default engine unchanged.
