### D1463. Pipe wheel steps from the ARM increment words, opt-in

- **Status:** accepted (default superseded by [D1920](D1920-pipe-wheel-steps-by-default.md))
- **Decided by:** agent, under the owner's opt-in rule for this work
- **Context:** The default Pipe bank steps a 12-TET ladder. The ARM writes increment and Fine Tune words that differ from it by less than 2 cent.
- **Decision:** `--pipe-steps on` (off by default) steps a Pipe layer with the words read from the user's OS update file.
- **Why:** The native phases then follow the firmware lane, without storing its tables (D128).
- **Alternatives:** Replace the default ladder (rejected: changes every Pipe sample and needs an OS file); copy the words into the source (rejected: D128).
- **Impact:** New switch and `organ/pipe_steps.rs`; default audio unchanged.
