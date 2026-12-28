### D1621. The piano FX1 bus word is in front of the insert effects

- **Status:** proposed; [D1946](D1946-piano-fx1-word-in-front-by-default.md) proposes it as the default
- **Decided by:** pending, the repo owner.
- **Context:** [D1486](D1486-piano-and-organ-level-as-the-firmware-sets-them.md) applies the piano bus word (2.85) next to the layer fader, behind the layer's rack (`ASSUMED` there). The insert effects then hear the piano about 9 dB under the firmware's level. On factory programs with a compressor or amp the wet render was 4 to 8 dB over the LLE (`Bounce Clav` 4 dB under), while clean pianos matched it.
- **Decision:** `--piano-fx1-front` multiplies the rack input by the word; the mix then does not apply it, and the delay bus scale does not add it ahead of the delay. It was added off by default, keeping the D1486 placement, because this one is `EMPIRICAL`, differs from the firmware records below and makes the envelope wah worse. D1946 turns it on by default, with `--legacy-piano-fx1-front`.
- **Why:** the LLE, on the programs with an amp or compressor: the wet level moves from 4 to 8 dB over (or 4 dB under) to within 1.6 dB (table below). No value is fitted. The stage order behind this is not closed: the FX1 records put 1.14 before the inserts and 2.5 behind the delay ([fx-delay-bus-and-colour](../research/fx-delay-bus-and-colour.md) s2), yet the amp and compressor read as if the whole word were in front, and the envelope wah as if none of it were (open below).
- **Alternatives:** split the word around the delay (needs a second gain inside the rack, under 1 dB of effect); keep the placement (wrong by 4 to 8 dB on the programs below).
- **Impact:** with the placement in front (the default under D1946), piano layers with a non linear effect change (about 149 of 384 factory programs, about 34 by more than 0.5 dB, 10 by 3 dB or more; measured by the author on the branch before the `main` merge of 12a81fa5). Dry and reverb only pianos render as before.

`lle_engine_run --fx-routing firmware --smp-gates`, note 60, velocity 100, effects on, held RMS native minus LLE, less the 6.02 dB DAC doubling (EMPIRICAL, one run; the gate write is a stand-in, [lle-mixed-program-piano](../research/lle-mixed-program-piano.md)):

| Program | Before this change | After | With `--legacy-piano-fx1` |
|---|---:|---:|---:|
| `Snappy D6` | +4.0 | -0.5 | -0.2 |
| `Bounce Clav` | -3.8 | +0.7 | +0.6 |
| `24 Frames J3` | +7.1 | +0.3 | +1.1 |
| `Fan Club Piano` | +8.1 | +1.3 | +2.4 |
| `LoFi Piano` | +8.1 | +1.6 | +2.4 |
| `Distorted Whl II` | +6.1 | +0.9 | +1.3 |
| `Astoria Grand` (reverb only) | +0.4 | +0.4 | +7.4 |

**Open: the envelope wah.** On the three programs below the level gets closer, but the wah sweeps higher than in the LLE, so the third octave colour gap grows. The LLE wah behaves as if it heard the piano about 9 dB under what its amp and compressor hear. The cause is not traced; the next step is a probe of the wah's input bus in the LLE.

| Program | Level gap before, after (dB) | Colour gap before, after (dB) |
|---|---|---|
| `Classic Wah Clav` | -3.1, -1.8 | 4.1, 15.4 |
| `Stereo Wah Clav` | -7.1, -1.6 | 7.0, 10.0 |
| `Wah EP Ondre J` | -8.3, +2.2 | 8.1, 11.9 |
