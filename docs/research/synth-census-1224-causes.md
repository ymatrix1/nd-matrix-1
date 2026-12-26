# The largest synth gaps of the 2026-12-24 census, by cause

- **Checked:** 2026-12-24, `main` at `fdd6589e`, OS v1.66, release build.
- **Sources (local, never committed):** `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, OS v1.66 images, `tools/lle_full_census.py`, `tools/lle_census_ablate.py`, `lle_census_native`. Data (numbers and program names only): [synth-census-2026-12-24-switches.csv](data/synth-census-2026-12-24-switches.csv).
- **Question:** why are the worst synth-only programs of the census far from the LLE, and which port closes each gap?

Every number is **EMPIRICAL** (one deterministic run against the LLE). Nothing here is compared with hardware.

## 1. Short answer

1. Most of the gap is in ports that exist and are off by default.
2. PR #1525 (pitch envelope) changes none of the eight programs.
3. One port fault shows up, the input units of the Filter Drive stage. Open PR #1448 fixes it.
4. No default changes here. Firmware cutoff fails the 17-clip D22 guard (D1296), and none of the switches has a hardware comparison in this note.

`SW` below is `--synth-fw-fm --synth-unison-sync --synth-filter-drive --synth-fw-cutoff --synth-lfo-unipolar --synth-stage3`.

Level is native minus LLE minus 10.7 dB, the median dry gap of the firmware routing in the census.

## 2. The eight programs, effects off

| Program | Default level / colour dB | `SW` level / colour dB | Switches that move it | Left over |
|---|---|---|---|---|
| Dramatic Opening (D) | -45.0 / 24.0 | -9.1 / 14.9 | unipolar cutoff LFO, firmware cutoff, filter drive | goes with arp and LFO (section 3) |
| Glow Chords Whl (D) | -34.2 / 19.3 | +0.6 / 3.7 | `--synth-stage3` (LP12, raw filter type 3) | within limits |
| Synth Clarinet (F) | +5.9 / 37.5 | -2.1 / 1.8 | `--synth-fw-fm` | within limits |
| Time Warp Saw (F) | -13.6 / 13.6 | -4.6 / 8.8 | unipolar LFO, firmware cutoff | goes with arp and LFO (section 3) |
| Short Chords (E) | -20.3 / 8.6 | -1.4 / 0.3 | unison sync, firmware cutoff, filter drive | within limits |
| Danceflr Peak MW (D) | -20.3 / 2.3 | -3.3 / 3.3 | `--synth-stage3` | width -21.4 dB; `--synth-stage-unison` moves it to +8.8 |
| J3 Soul Lead (E) | -9.6 / 1.0 | -3.0 / 0.3 | firmware cutoff, filter drive | effects on only (section 4) |
| ZigZag Arp J3 (F) | -18.3 / 7.7 | +2.0 / 7.5 | unison sync, filter drive with #1448 | width and colour go with arp (section 3) |

## 3. Arpeggiator and LFO

Method: arp off and LFO amount 0 on **both** sides, `SW` plus #1448, effects off. This used a temporary local ablation kind in `full_census/ablate.rs` (`arp_enabled = false`, `lfo_amount = 0`), not committed.

| Program | Colour dB, as stored | Colour dB, arp and LFO off |
|---|---:|---:|
| Dramatic Opening | 15.1 | 0.1 |
| Time Warp Saw | 8.8 | 0.0 |
| ZigZag Arp J3 | 8.5 | 0.2 |

Without #1448 ZigZag stays at 8.2 with both off, and at 0.1 with the drive also at 0.

So the static sound of the three matches. **Not shown:** that the rest is only start phase. The traces have other first pitches and onset times (Dramatic Opening sounds at about 100 ms in the LLE and 150 ms natively, an octave apart), which fits free-running arp and LFO clocks, but a fault in an arp or LFO law would look the same.

## 4. Effects on

| Program | Block | Finding |
|---|---|---|
| J3 Soul Lead | amp alone: colour 25 dB | The LLE's extra partials sit at `k x 1356.3 Hz` (43,402.34 / 32) plus or minus the note's harmonics: 832, 1094, 1619, 1880, 2450, 2975, 3807, 4331 Hz. Native has none. Likely the LLE's half-rate FX schedule ([fx-same-input](fx-same-input.md) s6); **not proven** |
| J3 Soul Lead | delay alone: colour 18 dB | Not diagnosed |
| Time Warp Saw | mod 2 alone: level -12 dB; amp alone: -10 dB (-4.6 dry) | Both units are those of [fx-same-input](fx-same-input.md) s6: the amp EQ gap is the LLE's, Spin cannot be judged against it |

One-block renders used the same kind of temporary ablation (`only_effects_bytes`).

## 5. All 116 synth-only programs

115 give a comparison (one is silent in the LLE). The default renders reproduce the census levels exactly (largest difference 0.0 dB). Score is the worst of level / 3, colour / 4, tail / 10 and width / 10 dB.

| Effects | Set | Median abs level dB | Median colour dB | Score at most 1 | Under 3 | 3 to 6 | 6 or more |
|---|---|---:|---:|---:|---:|---:|---:|
| off | default | 3.9 | 6.5 | 7 | 69 | 38 | 8 |
| off | `SW` | 2.3 | 3.2 | 35 | 98 | 17 | 0 |
| off | `SW` + #1448 | 2.3 | 3.1 | 39 | 97 | 18 | 0 |
| on | default | 3.9 | 5.9 | 10 | 75 | 32 | 8 |
| on | `SW` | 2.7 | 3.6 | 29 | 98 | 16 | 1 |
| on | `SW` + #1448 | 2.9 | 3.4 | 28 | 98 | 16 | 1 |

Against the default, effects on, `SW` moves 69 programs closer by more than 0.25 of a score unit and 10 further away. Largest regressions: Super Org Punch 4.6 to 5.8, Paisley Synth 1.0 to 1.7, Cut Trough Lead 2.7 to 3.3, Allround Lead 0.7 to 1.3.

## 6. Rerun

Build the image directory as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6, then run `tools/lle_full_census.py run` with a list of the programs. For `SW`, run `lle_census_native` again into a copy of the work directory (same `--ticks` and `--event`, plus the switches) and measure with `tools/lle_census_metrics.py measure`: the LLE renders are reused.

## Implications

- The six switches are the largest single step for synth programs against the LLE. A default flip is the owner's decision (D22).
- Stage 3 (D1393) and firmware cutoff (D1296) are still `proposed`.

## Follow-ups

- Explain the regressions of section 5 before any flip, Super Org Punch first.
- Capture the LLE arp step and LFO phase at note-on, and compare them with the native ones.
- Run the LLE FX units at the firmware call rate (bean `ns4-fxpr`), then judge section 4.
- J3 Soul Lead delay.
