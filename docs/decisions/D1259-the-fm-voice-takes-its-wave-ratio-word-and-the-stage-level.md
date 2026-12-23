### D1259. The firmware FM voice takes its wave ratio word and the stage level convention

- **Status:** accepted 2026-12-23.
- **Decided by:** task from the repository owner (the FM banks level, audio-remaining row 10).
- **Context:** `--synth-fw-fm` (D305) had no level check. Against the LLE voice record of `Synth Clarinet` it kept the type default in the wave ratio word `DM(0xC1599)` and played the stage through the `Fm` oscillator row.
- **Decision:** `FmVoice::select` writes the wave ratio into `arm[0]`. The stage path takes `GAIN_PER_P16` (`0.4 x` the stage, D140) and ignores the `--synth-p` row.
- **Why:** 430 cases of the ARM apply agree with the ratio within 2 ulp. With the LLE's phases and input words the stage matches sample for sample (2.0e-7); with the engine's zero phases the third-octave difference falls from 35.32 dB to 1.13 dB and the level matches within 0.01 dB ([fm-banks-1-2](../research/fm-banks-1-2.md) s11).
- **Alternatives:** Keep the `Fm` row and fit its value (rejected: the stage already holds its `P[16]`). Port the note-on operator phases too (not done: the ARM's rule that picks the offset per voice group is not read).
- **Impact:** Only `--synth-fw-fm` renders change. No default change (D22). Types 50..53 are checked on their input words, not sample for sample.
