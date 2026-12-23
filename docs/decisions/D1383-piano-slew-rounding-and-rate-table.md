### D1383. The piano slew rounds as MODE1 says and takes its rate word from the stroke table

- **Status:** accepted
- **Decided by:** agent (inside the opt-in `--piano-slew-fw`, D22)
- **Context:** two open points of the SMP slew path (`audio-remaining` row 12): single-LSB differences against the oracle on some multipliers, and a rate law whose rounding and cents terms were ASSUMED.
- **Decision:** (1) `piano/ext40.rs` rounds every operation to nearest even and `FIX` out of range gives all ones. (2) The rate word is the entry of the stroke record's 14 word table that the ARM reads, replacing the computed law of D110.
- **Why:** (1) `MODE1 = 0x1001CFC` has `TRUNC`, `RND32` and `ALUSAT` clear, and with that every oracle case matches exactly. (2) The ARM computes no pitch ratio at note-on; the words are in the file.
- **Alternatives:** keep the 1 LSB tolerance (the cause is known); keep the computed law (1 off in 14 % of the entries).
- **Impact:** default renders are bit-identical. Only `--piano-slew-fw` changes: for a note on its tuning (cents 0) rate words move by at most 2 in `d`; with tuning cents the old law also bent the rate, so the gap is larger (up to 28 in `d` over factory notes within twelve semitones below the root, 717 note and stroke points above 2), and further below the root the table clamps where the old law kept going. The loop rate of `sample_loop.rs` is not touched.
