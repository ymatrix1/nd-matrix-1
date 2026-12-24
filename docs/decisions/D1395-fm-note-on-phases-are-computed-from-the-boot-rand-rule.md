### D1395. FM note-on phases are computed from the boot `rand()` rule

- **Status:** accepted
- **Decided by:** the orchestrator task WP8 (b), on behalf of the owner
- **Context:** The DSP sets the FM operator phases at note-on from per-voice words. The ARM builds them at boot, one `rand()` (seed 1) per voice record.
- **Decision:** `synth/fw_fm/phases.rs` reimplements the rule and computes the records. It is opt-in (`--synth-fm-phases`). The engine voice slot takes the record of the same number.
- **Why:** The computed words equal the ARM's for every type, wave and record, so no firmware table has to be tracked or loaded (D128).
- **Alternatives:** Load the table from the user's OS file at run time (needs an emulated boot, because the table only exists in RAM); pseudo-random phases (not the firmware's); keep zero phases.
- **Impact:** The default render does not change. The hardware is assumed to draw nothing from `rand()` before this table, and its voice allocation is not matched.
