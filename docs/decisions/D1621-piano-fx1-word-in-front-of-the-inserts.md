### D1621. The piano FX1 bus word is in front of the insert effects

- **Status:** proposed 2026-12-26 (the switch is opt-in; making it the default needs the owner)
- **Decided by:** pending, the repo owner.
- **Context:** [D1486](D1486-piano-and-organ-level-as-the-firmware-sets-them.md) applies the piano bus word (2.85) next to the layer fader, behind the layer's rack (`ASSUMED` there). The insert effects then hear the piano about 9 dB under the firmware's level. On factory programs with a compressor or amp the wet render was 4 to 8 dB over the LLE (`Bounce Clav` 4 dB under), while clean pianos matched it.
- **Decision:** `--piano-fx1-front` (default off) multiplies the rack input by the word; the mix then does not apply it, and the delay bus scale does not add it ahead of the delay. The default keeps the D1486 placement, because the new one is `EMPIRICAL` and the owner has not approved a flip.
- **Why:** the LLE, on the programs with an amp or compressor: the wet level moves from 4 to 8 dB over (or 4 dB under) to within 1.6 dB (table below). No value is fitted. The FX1 records put 1.14 before the inserts and 2.5 behind the delay ([fx-delay-bus-and-colour](../research/fx-delay-bus-and-colour.md) s2); see the envelope wah paragraph below for why that agrees with the whole word in front of the inserts in engine units.
- **Alternatives:** split the word around the delay (needs a second gain inside the rack, under 1 dB of effect); keep the placement (wrong by 4 to 8 dB on the programs below).
- **Impact:** default renders do not change. With the switch, piano layers with a non linear effect change (about 149 of 384 factory programs, about 34 by more than 0.5 dB, 10 by 3 dB or more; measured by the author on the branch before the `main` merge of 12a81fa5). Dry and reverb only pianos render as before.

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

**Envelope wah (closed 2026-12-30).** The worse wah colour that this decision reported (4.1 to 15.4, 7.0 to 10.0, 8.1 to 11.9 dB) came from the oracle, which ran the FX cores at half the firmware pass rate, the default before [D1742](D1742-lle-fx-firmware-pass-rate-default.md). The LLE wah hears the piano at the `--piano-fx1-front` level. At the firmware rate the switch improves the wah colour with the rocker filter bypassed (9.4 to 3.6, 7.6 to 1.4, 10.2 to 9.9 dB); with it on, `Stereo Wah Clav` goes 8.4 to 9.6 dB on a source that already differs by 10 dB (OQ95). The stage order is also explained: `1.14` in front of the inserts in firmware units is within 0.6 dB of `2.85` in engine units. The table above was measured at half rate too: at the firmware rate `LoFi Piano` reads +3.5 and `Distorted Whl II` +2.9 dB. Numbers, and why [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md) is not met: [wah-input-level](../research/wah-input-level.md).
