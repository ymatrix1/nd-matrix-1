# Five synth switches on by default: factory sweep

- **Checked:** 2026-12-26, OS v1.66, release builds, Linux x86_64, `NS4_WAVE_TABLES` set to the v1.66 update file.
- **Sources (local, never committed):** factory backup `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, the v1.66 update file, `program_sweep` of `main` at `5a650d32` ("before") and of the branch ("after"). Numbers: [data/synth-five-default-sweep.csv](data/synth-five-default-sweep.csv) (default mode).
- **Question:** what do `--synth-fw-fm`, `--synth-unison-sync`, `--synth-filter-drive`, `--synth-lfo-unipolar` and `--synth-stage3` move over the 384 factory programs when they are on by default ([D1595](../decisions/D1595-five-synth-switches-default.md)), and do the opt-outs restore `main`?

`program_sweep` plays notes 48, 55, 64 and 72 at velocity 100. Levels are RMS of that render. All numbers are EMPIRICAL (one deterministic run).

## 1. Health, 384 programs

| Check | Default before | Default after | Firmware mode before | Firmware mode after |
|---|---:|---:|---:|---:|
| Panics, NaN or Inf | 0 | 0 | 0 | 0 |
| Silent programs | 0 | 0 | 0 | 0 |
| Programs with clipped samples | 3 | 2 | 5 | 4 |
| Programs with clamped frames | 3 | 2 | 10 | 9 |

No program becomes silent and none starts to clip. `Synth Clarinet` stops clipping (88 samples, 480 frames to 0). `Unclocked Pad` already clipped and is clamped on 240 frames instead of 76 (26 to 22 clipped samples); the frames move with `--synth-filter-drive`.

## 2. Level, default mode (firmware mode gives the same counts)

| Move | Programs |
|---|---:|
| Statistics change at all | 223 |
| More than 0.5 dB | 95 (67 up, 28 down) |
| 3 dB or more | 37 (24 up, 13 down) |
| 6 dB or more | 19 (8 up, 11 down) |

## 3. Per switch

One opt-out at a time against all five on.

| Switch | Programs changed | Over 0.5 dB | 3 dB or more | 6 dB or more | Range of the switch, dB |
|---|---:|---:|---:|---:|---|
| `--synth-fw-fm` | 24 | 22 | 10 | 8 | -10.3 to 0.0 |
| `--synth-unison-sync` | 25 | 10 | 3 | 2 | -1.1 to +10.1 |
| `--synth-filter-drive` | 204 | 62 | 17 | 3 | -2.2 to +6.9 |
| `--synth-lfo-unipolar` | 32 | 8 | 2 | 0 | -0.8 to +3.6 |
| `--synth-stage3` | 37 | 19 | 6 | 5 | -8.4 to +17.9 |

## 4. Programs that move 3 dB or more

"Change" is after against before. A switch column is what that switch adds with the other four on; the columns do not have to sum to the change.

| Program | Change dB | fm | sync | drive | unipolar | stage3 |
|---|---:|---:|---:|---:|---:|---:|
| Bank D/Glow Chords Whl | +22.5 | +0.0 | +0.0 | +4.0 | +0.0 | +17.9 |
| Bank F/ZigZag Arp J3 | +17.5 | +0.0 | +9.6 | +2.8 | +0.0 | +0.0 |
| Bank D/Danceflr Peak MW | +14.5 | +0.0 | +0.0 | -0.0 | +0.0 | +14.5 |
| Bank E/Short Chords | +12.6 | +0.0 | +10.1 | +2.4 | +0.0 | +0.0 |
| Bank C/Gray Pad Whl | -11.6 | -7.6 | +0.0 | -0.0 | +0.0 | -1.1 |
| Bank E/Pillow Fight | -10.7 | -4.4 | +0.0 | +0.0 | +0.1 | -8.4 |
| Bank B/Dyn FM Keys | -9.1 | -9.1 | +0.0 | +0.0 | +0.0 | -0.1 |
| Bank B/FM Cloud Whl | -8.6 | -8.6 | +0.0 | +0.0 | +0.0 | +0.0 |
| Bank D/Rich FM Pad Whl | -8.0 | -10.3 | +0.0 | -0.4 | +0.0 | +0.4 |
| Bank D/Mirror Image Pad | -7.7 | +0.0 | +0.0 | -0.0 | +0.0 | -7.7 |
| Bank D/Super Org Punch | -7.7 | +0.0 | +0.0 | +0.0 | +0.0 | -7.7 |
| Bank F/Synth Clarinet | -7.3 | -7.3 | +0.0 | +0.0 | +0.0 | +0.0 |
| Bank E/Statement Syn Bs | +6.9 | +0.0 | +0.0 | +6.9 | +0.0 | +0.0 |
| Bank F/FM Keys Pad Whl | -6.9 | -6.9 | +0.0 | +0.0 | +0.0 | +0.0 |
| Bank E/Wet Funk Syn Bs | +6.6 | +0.0 | +0.0 | +6.6 | +0.0 | +0.0 |
| Bank F/Hip split | -6.2 | -6.1 | +0.1 | +0.0 | +0.0 | +0.0 |
| Bank C/Digi Heaven | -6.1 | -6.2 | +0.0 | -0.0 | +0.0 | +0.0 |
| Bank A/80s Sci-Fi | +6.1 | +0.0 | +0.0 | +6.0 | +0.0 | +0.0 |
| Bank C/Daft Lead | +6.0 | +0.0 | +1.3 | +0.0 | +2.1 | +0.0 |
| Bank F/Analog Creature | +6.0 | +0.0 | +0.0 | +5.3 | +0.3 | +0.0 |
| Bank D/Dramatic Opening | +5.4 | +0.0 | +0.0 | +1.4 | +3.6 | +0.0 |
| Bank D/Sundae Lead | +4.9 | +0.0 | +0.1 | +4.9 | +0.0 | +0.0 |
| Bank D/Space Bass | +4.4 | +0.0 | +0.0 | +4.4 | +0.0 | +0.0 |
| Bank A/4 Osc Funk Bass | +4.4 | +0.0 | +0.0 | +4.5 | -0.1 | +0.0 |
| Bank D/Rose Synth Piano | +4.4 | +0.0 | +2.1 | +2.1 | +0.0 | +0.0 |
| Bank C/J3 Warm 80s Brs | +4.4 | +0.0 | +4.4 | +0.0 | +0.0 | +0.0 |
| Bank A/Aeon Pad Whl | -4.2 | -1.7 | +0.0 | +0.3 | +0.0 | -0.6 |
| Bank E/Big White Scape | +4.1 | +0.0 | +0.0 | +4.1 | +0.0 | +0.0 |
| Bank C/Gravity Pattern | +4.0 | +0.0 | +0.0 | +4.0 | +0.0 | +0.0 |
| Bank D/Trumpet Synth | +3.8 | +0.0 | +0.0 | +3.8 | +0.0 | +0.0 |
| Bank B/Marcus Solo J3 | +3.8 | +0.0 | +0.0 | +3.8 | +0.0 | +0.0 |
| Bank C/Night Gaunts Whl | +3.7 | +0.0 | +0.0 | +3.6 | +0.0 | +0.0 |
| Bank E/Classic Syn Bass | +3.6 | +0.0 | +0.0 | +3.6 | +0.0 | +0.0 |
| Bank E/J3 Split Special | +3.6 | +0.0 | +0.0 | +3.6 | +0.0 | +0.0 |
| Bank F/Slow Motion Pad | +3.5 | +0.0 | +0.5 | +2.6 | +0.0 | +0.0 |
| Bank C/Andromeda | +3.4 | +0.0 | +0.0 | +3.3 | +0.1 | +0.0 |
| Bank B/Chrome Layer | -3.2 | -3.5 | +0.0 | +0.8 | +0.0 | +0.0 |

## 5. Opt-outs restore `main`

| Check | Result |
|---|---|
| Sweep of the branch with the five `--legacy-synth-*` opt-outs against `main` | identical statistics, 384 of 384, both modes |
| `ns4 render-patch` WAV (note 60, velocity 100, 3 s), 21 programs from the table above and `Unclocked Pad`, `12dB Sweep` | byte identical, 21 of 21 |
| `--legacy-all`, `Glow Chords Whl`, branch against `main` | byte identical |

`render_hash`: the `organ`, `piano` and `fx` segments are byte identical to `main`; `engine` and `synth` change (they use the layer defaults) and are re-recorded.

## 6. CPU

`ns4 bench` (7 layers, 88 keys), one run each: 86 % of one core before, 88 % after (EMPIRICAL, one run; the spread between runs was not measured).

## Implications

- The switches are not level neutral. `--synth-stage3` and `--synth-fw-fm` move the most per program, `--synth-filter-drive` moves the most programs, because the Ladder24 stage runs at Drive 0 too ([synth-filter-drive](synth-filter-drive.md)).
- The stage also runs on a layer whose filter is off, with the curve of its stored filter type (ASSUMED). 91 programs have such a layer; `--synth-filter-drive` moves 4 of them by more than 0.5 dB (up to +3.8, `Marcus Solo J3`), from any of their layers.

## Follow-ups

- Hardware levels of the programs in section 4.
- What the chip's drive stage does with the filter off.
