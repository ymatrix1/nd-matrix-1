### D1316. The Pipe2 wave is opt-in and loaded from the user's file

- **Status:** accepted
- **Decided by:** task brief (port what explains the gap, never change a default)
- **Context:** `Pipe2` played the wave of `Pipe1`, 12 to 17 dB of dry colour away from the LLE. The firmware's mix stage reads the second column of the bank's wave table for `Pipe2` ([organ-dry-gap-by-model](../research/organ-dry-gap-by-model.md)).
- **Decision:** `--pipe2-wave on` (`OrganLayer::set_pipe2_wave`) reads that column from the user's OS update file at setup. Off by default.
- **Why:** The column has no closed form, and firmware tables are not committed (D128). Every default stays as it is.
- **Alternatives:** Commit the table (D128 forbids it). Fit a harmonic sum to it (a second wave that only approximates the file). Make it the default (changes audio and needs a file).
- **Impact:** Default output and `render_hash` are unchanged. With the option and the file, the two factory `Pipe2` programs come within 0.2 dB of the LLE.
