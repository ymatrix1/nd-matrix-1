# Piano FX1 word in front by default: the D22 guard

- **Checked:** 2026-12-27, `main` at `064c7b090` against that commit plus this change, OS v1.66.
- **Sources (local, never committed):** the Part A demo video, three lesson clips, the factory bank. `tools/synth_validate.py` (17 clips), `tools/emu_vs_hw.py --confirmed-only` (26 segments, default variant), `optin_sweep` (384 programs, 1 s).
- **Question:** what does the default change move, and what gets worse?

Score is the mean absolute band delta against the hardware in dB; lower is better. EMPIRICAL.

| Set | `main` | front placement |
|---|---:|---:|
| 17 synth clips, mean (none changes) | 3.435 | 3.435 |
| 26 demo segments, mean | 2.727 | 2.745 |

One segment changes and it gets **worse**: `super_lp24_sidechain` (`Sidechain Whl II`), 3.67 to 4.14. **No segment gets better**, so this guard gives no support to the change; its support is the owner's A/B comparison (reported, not re-run here) and the LLE table of D1621.

| `super_lp24_sidechain`, native minus hardware | `main` | front |
|---|---:|---:|
| RMS | +2.9 dB | +0.3 dB |
| Brilliance, 3 to 8 kHz | +11.1 dB | +13.3 dB |
| Air, 8 to 20 kHz | -1.9 dB | +1.6 dB |
| Attack | 104 ms | 117 ms |

Over 384 programs 150 renders change, 26 by more than 0.5 dB RMS (at most 6.99 dB, `Bounce Clav`, -23.06 to -29.56 dBFS on a four note render); no new clip, silence, NaN or panic. The golden render hash is unchanged.

## Cause

Piano A of `Sidechain Whl II` (upright, timbre Bright) has Amp EQ, compressor, PUMP, delay and reverb on. The change multiplies the rack input by the piano bus word (+9.10 dB), so the non linear stages before the delay work at a higher level: the level gap closes and the upper bands rise. Which of those stages adds the brightness is **not isolated** (bean `ns4-pfsc`).

## Implications

- The segment's level improves while its spectrum gets worse, and the score reads spectrum only.

## Follow-ups

- Isolate the insert effect in `Sidechain Whl II`.
- The envelope wah item of D1621 stays open and is now in the default.
