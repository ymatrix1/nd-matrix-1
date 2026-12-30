# Synth Unison over the factory bank against the LLE, with CPU cost, and the programs `--synth-fw-cutoff` moves away

- **Checked:** 2026-12-29, `main` at `b4922993`, OS v1.66, factory bank RevK v1.66, release build, Rust 1.101.0.
- **Sources (local, never committed):** the OS update and factory bank named in `AGENTS.md`; `tools/lle_full_census.py` (290 oracle runs, none failed; `NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`), `lle_census_native` for each variant, `lle_census_metrics.measure_row`. Data (numbers and program names only): [data/synth-unison-census.csv](data/synth-unison-census.csv), [data/synth-unison-cpu.csv](data/synth-unison-cpu.csv).
- **Question:** what do `--synth-stage-unison`, `--synth-unison-sync` and `--synth-fw-fm` still change on current `main`, what does Unison cost, and why do some programs move away from the LLE with `--synth-fw-cutoff`?

Every number is `EMPIRICAL`: one deterministic run, note 60, velocity 100. The LLE is not the instrument. Level is relative to the 10.7 dB median dry gap of the default run. Score 1 is one census limit (level 3, colour 4, tail 10, width 10 dB).

**Set:** the 135 programs with an enabled synth layer at Unison 1 to 3 (`unison` 1 in the CSV), plus 10 others that were further from the LLE with `--synth-fw-cutoff` on 2026-12-27 or 2026-12-29 (145 in all).

## 1. Unison

`stage-unison` is the default with the OS update file since D1666 and `fw-fm` since D1595. So "with file" below is the current default, and "no file" is a user without it.

| Variant (135 Unison programs) | Median score | Score 1 or under | 3 or over | Width over 10 dB, dry / effects on |
|---|---:|---:|---:|---:|
| With file (default) | 1.50 | 29 | 15 | 12 / 6 |
| With file, `--synth-unison-sync` | 1.50 | 29 | 15 | 12 / 6 |
| With file, `--legacy-synth-stage-unison` | 1.60 | 24 | 16 | 54 / 19 |
| With file, `--synth-voice-channels` | 1.50 | 30 | 15 | 10 / 5 |
| With file, `--synth-fw-cutoff` | 1.20 | 52 | 8 | 12 / 6 |
| No file | 1.70 | 20 | 17 | 53 / 19 |
| No file, `--synth-stage-unison --synth-unison-sync --synth-fw-fm` | 1.63 | 24 | 16 | 11 / 6 |

- `--synth-unison-sync` changes no metric with the file, and no sample in the CPU renders of section 2: the channel's lane phases replace its start phases (`voice_alloc.rs`). It acts only without the file.
- Without the file the three switches reach the width of the default with it.
- `--synth-voice-channels` (30 of the 135 change in section 2): 8 better and 3 worse by over 0.1 score excess. Worst: `Big Analog Pluck`.

### 1.1 `--synth-fm-unison`

It is no longer "too wide" ([synth-unison-width](synth-unison-width.md) s2, +2.8 against -17.8 dB): its copies start in phase since 2026-12-24 ([synth-fm-unison](synth-fm-unison.md)). Over the 16 FM Unison programs with `--legacy-synth-fw-fm`, its dry width is within 5 dB of `fw-fm` on 14 (`Aerial Gaze` +10.5 dB is the largest difference), but the score stays that of the placeholder voice (for example `Coral Whl` 5.00 against 1.10 with `fw-fm`). Use `fw-fm`. No change to the switch.

### 1.2 Programs still over 10 dB in width (default)

| Programs | With | Result (dry dB) |
|---|---|---|
| Chrome Layer, Big Synth Whl, Eddie OB | `--synth-layer-pan` (PR #1984 makes it the default) | -15.4, -12.1, -11.1 to 1.0, -1.4, -1.8 |
| Digi Heaven | `--synth-layer-pan` | -11.3 to -5.5 |
| Wind Section 1, Stereo AnaStr II | `--sample-unison-fw` (opt-in) | 11.2, -11.9 to 3.4, 1.1 |
| Digi Keys Pad, Pinky Lead, Unity Whl, Santoor Pluck, Big Analog Pluck, Big Felt Pad Whl (dry); Gray Pad Whl, Lush Synth Str, Rich FM Pad Whl (effects on) | none of the above | not traced |

## 2. CPU cost

`ns4 render-patch`, the whole program with its effects, a held C3 E3 G3 C4 chord, 2 s at 48 kHz, one thread, the faster of two runs minus the start-up time, Intel Xeon 2.30 GHz container. "Core load" is CPU time over audio time. Not the target machine: read the ratios.

| Variant | Programs | Mean core load | Total CPU against default |
|---|---:|---:|---:|
| Default (with file) | 135 | 25.9 % (max 56 %) | 1.000 |
| `--legacy-synth-stage-unison` | 135 | 25.4 % | 0.980 |
| `--legacy-synth-fw-fm` (FM Unison only) | 16 | 35.3 % | 0.840 |
| `--synth-voice-channels` | 135 | 25.9 % | 1.000 |
| `--synth-fw-cutoff` | 135 | 26.3 % | 1.012 |
| `--synth-unison-sync` | 135 | 25.9 % | 0.998 |

So the stage Unison costs about 2 % and the firmware FM stage about 19 % on the programs that use it. On those 16 the default mean core load is 42 %.

## 3. `--synth-fw-cutoff`

Over the 145: 47 closer and 10 further by over 0.1 score excess (effects on). Of the 28 programs that were further in the runs of 2026-12-27 and 2026-12-29, 5 still are. `Oo Pad Whl` and `TapePiano AT`, the worst two then, are no longer further. The full bank was not rerun, so programs outside the 145 are not covered.

| Further now | Added excess | What moves |
|---|---:|---|
| Rich FM Pad Whl | 0.79 | colour 5.6 to 7.8 dB, level -3.7 to -4.4 (below) |
| 70s CP Strings | 0.35 | colour 13.6 to 15.0 dB; a WAVE program that is 13.6 dB off without the switch (not traced) |
| Digi Keys Pad | 0.20 | level -5.1 to -5.7 dB |
| Ice Pad, Stereo AnaStr II, Hera Pad Whl, Marimba Pad Whl, Sidechain String, Widthh, Rudiments | 0.12 to 0.19 | mostly level, by 0.2 to 0.8 dB; Hera's colour improves from 4.5 to 0.6 dB |

**Rich FM Pad Whl**, dry, level / colour in dB, default then switch:

| Layer alone | Default | `--synth-fw-cutoff` |
|---|---|---|
| A | -1.3 / 1.8 | -2.5 / 0.5 |
| B | -2.2 / 2.4 | -2.1 / 1.8 |
| C | -1.6 / 2.1 | -2.3 / 0.1 |

Each FM layer alone is closer in colour with the switch. The loss appears only in the sum of the three, so it is a matter of their balance (levels move by -1.2, +0.1 and -0.7 dB), not of one layer's filter. With all resonance off the colour is 2.3 against 4.0 dB, with all modulation off 4.2 against 3.4 dB. The mix term was not traced further.

No port fault was found and no code changes here.

## Reproduce

Image directory: [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6. `lle_census_native` over the bank with `--ticks 14000 --event 1500:on:60:100 --event 9500:off:60`, keep the index rows of the set, `lle_full_census.py run`, then render each variant with `--only-file` into its own directory and measure it against the same `lle/` renders. Run `lle_census_native` with `--jobs 1`: four jobs ran out of memory on a 15 GB machine.

## Implications

- There is nothing left to port for Unison width in the three switches. The levers are `--synth-layer-pan` (PR #1984) and `--sample-unison-fw`.
- `--synth-unison-sync` is a candidate for retirement, or to be kept only for runs without the OS update file. A default flip would change nothing with the file.
- Flipping `--synth-fw-cutoff` still needs the owner's D22 decision.

## Follow-ups

- Trace the nine programs of section 1.2 that no switch closes.
- Trace 70s CP Strings (WAVE colour).
