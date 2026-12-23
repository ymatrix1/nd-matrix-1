### D1362. The Vox start words are read from the OS update file; without it the same Vox chain runs from our own start phases

- **Status:** proposed 2026-12-23
- **Decided by:** pending (the repo owner)
- **Context:** `organ/vox_image.rs` (class B, D128) held 169 words of the PNO image. The Vox bank is the model default since D292. A first version of this change fell back to the `legacy_vox` float path without the file; that was 9 to 23 dB louder on single keys, because the float path has its own ASSUMED bus scale, no output sections and another drawbar law.
- **Decision:** `organ/vox_data.rs` reads the words from the user's file when an organ layer is built. Without a file the ported chain still runs: a golden ratio spread of the start phases (ASSUMED), LFO phase 0, and no 36-sine bank.
- **Why:** Only the start phases and the sine bank come from the file; everything else is already the project's own port, so keeping it holds level and timbre with no firmware word and no fitted constant. On the hardware the phases at a key press are arbitrary.
- **Alternatives:** The float path (rejected: the level jump above). A level trim on the float path (rejected: the gap is not constant, and a trim fitted to one point is tuning). Closed forms for the sine bank (not done: its gains, base and polynomial are firmware values). Keep the table until the first-run file step exists (D1161).
- **Impact:** With the file the render is byte identical. Without it, held RMS is within 0.3 dB of the render with it, except top keys on sine rows (1.1 to 7.0 dB lower, below -40 dBFS); per partial levels of chords differ with the phases ([organ-vox-start-state](../research/organ-vox-start-state.md)). `tools/fw-derived-baseline.txt` shrinks by one.
