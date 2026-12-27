# Synth band pass at top cutoff: the chip's rate against the host's

- **Checked:** 2026-12-27, OS v1.66, release builds, Linux x86_64.
- **Sources (local, never committed):** factory backup `Nord Stage 4 Factory Restore RevK v1.66.ns4b`; `tools/lle_full_census.py` renders of `Silent Upright` and `Unclocked Pad` (MIDI 60, velocity 100) on `main` at `987ad01f9`, also with `--ablate filter`; [data/synth-filter-tables.csv](data/synth-filter-tables.csv).
- **Question:** why is the census gap of `Silent Upright` (one synth layer: white noise, band pass, cutoff knob 127, resonance 0, filter envelope 0) unexplained?

## Side

Source side. The piano is not in the oracle render of this mixed program, and every effect is off in these runs.

| Dry held level, native minus LLE, after the run's median offset of 10.1 dB | dB | Colour gap dB |
|---|---:|---:|
| Band pass | +10.2 | 9.4 |
| Filter off on both sides (`--ablate filter`) | -2.5 | 1.3 |

The noise source matches. The band pass adds the difference: the LLE output rises by 8 dB with it, the native one by 21 dB.

## Cause

| | Chip | Native |
|---|---|---|
| Rate of the stage | `2F` = 86,804.69 Hz | host rate |
| Cutoff at knob 127 | 30.5 kHz, `R = 1.99` (VERIFIED, [synth-knob-words](synth-knob-words.md)) | clamped to `0.49 fs`, `R` about 32 |

At the host rate the clamped band pass rings just under Nyquist.

Band pass over filter off, dB. "Model" is the two-section recursion of [synth-stage-equations](synth-stage-equations.md) s3 with `cin = 1.98`, damping 2, run on an impulse.

| Hz | LLE | Native | Model at `2F`, output folded back | Model, two steps a host sample, first output | Same, second output | Same, mean |
|---:|---:|---:|---:|---:|---:|---:|
| 1,600 | -14.5 | -11.1 | -12.8 | -32.7 | -35.7 | -36.1 |
| 6,400 | 6.0 | 2.7 | 8.4 | -1.6 | -8.4 | -10.5 |
| 12,000 | 11.0 | 14.5 | 13.0 | 8.2 | 1.7 | -2.3 |
| 17,000 | 11.0 | 26.7 | 12.7 | 10.6 | 4.9 | -1.3 |
| 21,000 | 10.2 | 29.7 | 12.1 | 11.0 | 5.6 | -1.7 |

The folded model follows the LLE from 1.6 to 21 kHz within about 2 dB, before the 3 dB that folding adds to the filter-off reference. At the host rate only "first output" reaches the LLE at the top. It stays low in the middle because the input is held over both steps, while the chip's noise generator makes two samples per host sample. Below 1.6 kHz the LLE ratio stays near -21 dB and no model does: not explained.

## Port

Opt-in `--synth-filter-2f` (`FwCoefs::at_stage_rate`): on the strip chain the low, high and band pass stages take `R = min(tan(pi fc / 2F), 1.99)`, run two steps per host sample on the held input and output the first.

| Part | Tag |
|---|---|
| Recursion, tables, `R` law and clip | VERIFIED (cited notes) |
| Held input, first step as the output | ASSUMED: matches the LLE at the top of this one program |
| Low and high pass at this rate | ASSUMED as a port of the same rule; only the band pass was compared |

`Silent Upright` goes from +10.2 to -3.8 dB dry. Its colour gap does not improve (9.4 to 9.9): the middle band above. `Unclocked Pad` does not move: its level comes from a sample layer.

## Over the factory bank

| Check | Result |
|---|---|
| Census, native `main` at `987ad01f9` against the LLE renders of the 2026-12-27 census (MIDI 60, effects on; [data/synth-filter-2f-census.csv](data/synth-filter-2f-census.csv)) | 16 programs move by 0.3 dB or more: 7 closer, 4 further, excess over the limits down by 2.9 limit units; none crosses the large-gap line either way |
| Largest changes | `Boxxx` level gap 5.6 to 0.9 dB; `Silent Upright` 15.6 to 11.0; `ScissorSplit Whl` -15.0 to -12.7; `Widthh` 4.8 to 8.1 (further) |
| `program_sweep`, 384 programs, off against on | no panic, NaN, Inf or silent program in either; clipped programs 2 and 2 (default mode), 6 and 6 (firmware mode); render statistics change on 173, one by more than 0.5 dB RMS |

The census levels there are relative to each run's median; `Silent Upright` in the first table uses the 10.1 dB offset.

## Implications

- It stays opt-in. It moves filtered synth programs and has no D22 guard numbers: the 17 hardware clips are not in the repository.

## Follow-ups

- Two noise samples per host sample for the noise oscillator under the flag.
- D22 guard run by someone who has the clips.
- The low end of the LLE ratio.
