### D1843. The firmware's per-voice peaking EQ of samples is on by default

- **Status:** accepted
- **Decided by:** the agent of the pull request, under the owner's standing approval as that pull request quotes it: "I approve everything you recommend" (translated from Portuguese). The reviewing session did not receive it from the owner for this change. The merge of pull request 1843 applies it.
- **Context:** PNO core 2 runs one peaking EQ band on each sample voice (bean `ns4-sq7e`, found by pull request 1711). The engine did not model it.
- **Decision:** `SAMPLES` voices run the band (`synth/sample_eq/`) when the OS update file named by `NS4_WAVE_TABLES` is readable. `--sample-voice-eq off` or `--legacy-all` turn it off. Without the file the render is unchanged.
- **Why:** the coefficient and band gain words equal those of the running DSP on two factory samples at two velocities and three keys, and the law equals the Python model that was checked against the ARM and DSP code.
- **Alternatives:** opt-in until the audio of the band can be compared (PNO core 2 is silent for a sample voice in the harness, and no hardware recording was compared).
- **Impact:** with the OS file, 35 of 384 factory programs change; the median RMS change is 0.07 dB, 3 change by more than 1 dB and the largest is 3.99 dB (Solo Flute). The table index `key + 4` is `EMPIRICAL` and keeping the centre frequency in Hz at other host rates is `ASSUMED`. Spec [synth-engine](../specs/synth-engine.md).
