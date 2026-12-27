### D1843. The firmware's per-voice sample EQ is on by default with an OS update file

- **Status:** accepted
- **Decided by:** the repo owner, 2026-12-27, answering the table of blocked work (sample equalizer marked "Approve"): "I approve everything you recommend" (translated from Portuguese). Default on was given for a port that matches the firmware.
- **Context:** PNO core 2 runs one peaking EQ band per sample voice, from the sample's `\0sty` curve and six coefficient rows of the firmware. The engine did not model it (bean `ns4-sq7e`, [fx-swept-bank-eq](../research/fx-swept-bank-eq.md)).
- **Decision:** play the band on `SAMPLES` voices by default when `NS4_WAVE_TABLES` names a readable OS update file. `--sample-voice-eq off` and `--legacy-all` turn it off.
- **Why:** the three coefficient words equal the running DSP's for two factory samples (two velocities, three keys), and the law equals the Python model that is checked against the ARM routine and the DSP code.
- **Alternatives:** opt-in (rejected: the words match); commit the coefficient rows (rejected: D128, they are read from the user's file).
- **Impact:** 35 of 384 factory programs change with the file (RMS delta median 0.07 dB, max 3.99 dB, no clipping), measured before merging `main` of 2026-12-27. Without the file nothing changes. Open: the table index `key + 4` is measured but not traced, other host rates keep the centre frequency (ASSUMED), and the band's audio was not compared.
