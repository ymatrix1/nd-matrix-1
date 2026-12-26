# Synth switches on by default: factory sweep

- **Checked:** 2026-12-26, OS v1.66, release builds, Linux x86_64, `NS4_WAVE_TABLES` set to the v1.66 update file.
- **Sources (local, never committed):** factory backup `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, the v1.66 update file, `program_sweep` of `main` at `1d625845` ("before") and of the branch ("after"). Numbers: [data/synth-five-default-sweep.csv](data/synth-five-default-sweep.csv) (default mode).
- **Question:** what do `--synth-fw-fm`, `--synth-filter-drive`, `--synth-lfo-unipolar` and `--synth-stage3` move over the 384 factory programs when they are on by default ([D1595](../decisions/D1595-five-synth-switches-default.md)), do the opt-outs restore `main`, and why does `--synth-unison-sync` stay opt-in?

`program_sweep` plays notes 48, 55, 64 and 72 at velocity 100. Levels are RMS of that render. All numbers are EMPIRICAL (one deterministic run).

## 1. Health, 384 programs

| Check | Default before | Default after | Firmware mode before | Firmware mode after |
|---|---:|---:|---:|---:|
| Panics, NaN or Inf | 0 | 0 | 0 | 0 |
| Silent programs | 0 | 0 | 0 | 0 |
| Programs with clipped samples | 8 | 7 | 10 | 9 |
| Programs with clamped frames | 8 | 7 | 15 | 14 |

No program becomes silent and none starts to clip. `Synth Clarinet` stops clipping (88 samples, 480 frames to 0). `Unclocked Pad` already clipped and is clamped on 240 frames instead of 76 (26 to 22 clipped samples); the frames move with `--synth-filter-drive`.

## 2. Level, default mode (firmware mode gives the same counts)

| Move | Programs |
|---|---:|
| Statistics change at all | 230 |
| More than 0.5 dB | 98 (68 up, 30 down) |
| 3 dB or more | 33 (20 up, 13 down) |
| 6 dB or more | 16 (6 up, 10 down) |

## 3. Per switch

One opt-out at a time against all four on.

| Switch | Programs changed | Over 0.5 dB | 3 dB or more | 6 dB or more | Range of the switch, dB |
|---|---:|---:|---:|---:|---|
| `--synth-fw-fm` | 24 | 22 | 10 | 7 | -10.3 to 0.0 |
| `--synth-filter-drive` | 219 | 63 | 18 | 4 | -2.2 to +7.9 |
| `--synth-lfo-unipolar` | 32 | 9 | 3 | 0 | -0.8 to +4.7 |
| `--synth-stage3` | 37 | 21 | 6 | 5 | -8.4 to +17.9 |

## 4. Why `--synth-unison-sync` stays opt-in

[synth-lane-phases](synth-lane-phases.md) (2026-12-26, after the owner's approval) shows that the chip starts Unison voices in phase only on the first note after a load: the LLE reads +4.3, -1.2 and -0.9 dB (Unison 3 minus Unison 0, first 0.2 s) on notes 1 to 3, the switch reads +4.4 on all three. As a default it would raise the onset of later Unison notes by about 5 dB over the chip.

An earlier run of this sweep with the switch also on (against `5a650d32`) had it change 25 programs, 3 of them by 3 dB or more, up to +10.1 dB (`Short Chords`, `ZigZag Arp J3`).

## 5. Programs that move 3 dB or more

"Change" is after against before. A switch column is what that switch adds with the other three on; the columns do not have to sum to the change.

| Program | Change dB | fm | drive | unipolar | stage3 |
|---|---:|---:|---:|---:|---:|
| Bank D/Glow Chords Whl | +22.5 | +0.0 | +4.0 | +0.0 | +17.9 |
| Bank D/Danceflr Peak MW | +14.5 | +0.0 | -0.0 | +0.0 | +14.5 |
| Bank C/Gray Pad Whl | -11.6 | -7.6 | -0.0 | +0.0 | -1.1 |
| Bank E/Pillow Fight | -10.7 | -4.4 | +0.0 | +0.1 | -8.4 |
| Bank B/Dyn FM Keys | -9.1 | -9.1 | +0.0 | +0.0 | -0.1 |
| Bank B/FM Cloud Whl | -8.6 | -8.6 | +0.0 | +0.0 | +0.0 |
| Bank D/Rich FM Pad Whl | -8.0 | -10.3 | -0.4 | +0.0 | +0.4 |
| Bank F/ZigZag Arp J3 | +7.9 | +0.0 | +7.9 | +0.0 | +0.0 |
| Bank D/Mirror Image Pad | -7.7 | +0.0 | -0.0 | +0.0 | -7.7 |
| Bank D/Super Org Punch | -7.7 | +0.0 | +0.0 | +0.0 | -7.7 |
| Bank F/Synth Clarinet | -7.3 | -7.3 | +0.0 | +0.0 | +0.0 |
| Bank E/Statement Syn Bs | +6.9 | +0.0 | +6.9 | +0.0 | +0.0 |
| Bank F/FM Keys Pad Whl | -6.9 | -6.9 | +0.0 | +0.0 | +0.0 |
| Bank E/Wet Funk Syn Bs | +6.6 | +0.0 | +6.6 | +0.0 | +0.0 |
| Bank F/Hip split | -6.4 | -6.4 | +0.0 | +0.0 | +0.0 |
| Bank A/80s Sci-Fi | +6.1 | +0.0 | +6.0 | +0.0 | +0.0 |
| Bank F/Analog Creature | +6.0 | +0.0 | +5.3 | +0.3 | +0.0 |
| Bank C/Digi Heaven | -5.7 | -5.8 | -0.0 | +0.0 | +0.0 |
| Bank D/Dramatic Opening | +5.4 | +0.0 | +1.4 | +3.6 | +0.0 |
| Bank D/Sundae Lead | +4.8 | +0.0 | +4.8 | +0.0 | +0.0 |
| Bank C/Daft Lead | +4.7 | +0.0 | +0.0 | +4.7 | +0.0 |
| Bank D/Space Bass | +4.4 | +0.0 | +4.4 | +0.0 | +0.0 |
| Bank A/4 Osc Funk Bass | +4.4 | +0.0 | +4.5 | -0.1 | +0.0 |
| Bank A/Aeon Pad Whl | -4.2 | -1.7 | +0.3 | +0.0 | -0.6 |
| Bank E/Big White Scape | +4.1 | +0.0 | +4.1 | +0.0 | +0.0 |
| Bank C/Gravity Pattern | +4.0 | +0.0 | +4.0 | +0.0 | +0.0 |
| Bank D/Trumpet Synth | +3.8 | +0.0 | +3.8 | +0.0 | +0.0 |
| Bank B/Marcus Solo J3 | +3.8 | +0.0 | +3.8 | +0.0 | +0.0 |
| Bank C/Night Gaunts Whl | +3.7 | +0.0 | +3.6 | +0.0 | +0.0 |
| Bank E/Classic Syn Bass | +3.6 | +0.0 | +3.6 | +0.0 | +0.0 |
| Bank C/Andromeda | +3.4 | +0.0 | +3.3 | +0.1 | +0.0 |
| Bank E/J3 Split Special | +3.3 | +0.0 | +3.3 | +0.0 | +0.0 |
| Bank B/Chrome Layer | -3.2 | -3.5 | +0.8 | +0.0 | +0.0 |

## 6. Opt-outs restore `main`

| Check | Result |
|---|---|
| Sweep of the branch with the four `--legacy-synth-*` opt-outs against `main` | identical statistics, 384 of 384, both modes |
| `ns4 render-patch` WAV (note 60, velocity 100, 3 s), 19 programs from the table above and `Unclocked Pad`, `12dB Sweep` | byte identical, 21 of 21 |
| `--legacy-all`, `Glow Chords Whl`, branch against `main` | byte identical |

`main` was merged again up to `12a81fa5` (host-rate work of D1600) after the sweep: the 21 WAV comparisons with the four opt-outs were repeated against that `main`, byte identical 21 of 21; the sweep was not repeated.

A later merge brought D1588 (compressor call rate) and the volume ramp of pull request 1586 to `main`. The sweep and the WAV comparisons were not repeated on it; the `engine` golden and the plugin hash were re-recorded for both changes together.

`render_hash`: the `organ`, `piano` and `fx` segments are byte identical to `main`; `engine` and `synth` change (they use the layer defaults) and are re-recorded.

## 7. CPU

`ns4 bench` (7 layers, 88 keys), five runs each, alternating: 75 to 78 % of one core before, 83 to 84 % after, leaving out one run where both read about 100 % (EMPIRICAL).

## Implications

- The switches are not level neutral. `--synth-stage3` and `--synth-fw-fm` move the most per program, `--synth-filter-drive` moves the most programs, because the Ladder24 stage runs at Drive 0 too ([synth-filter-drive](synth-filter-drive.md)).
- The stage also runs on a layer whose filter is off, with the curve of its stored filter type (ASSUMED). 91 programs have such a layer; `--synth-filter-drive` moves 4 of them by more than 0.5 dB (up to +3.8, `Marcus Solo J3`), from any of their layers.
- The defaults cost about 7 points of one core on the worst case bench.

## Follow-ups

- Hardware levels of the programs in section 5.
- What the chip's drive stage does with the filter off.
- A unison start phase per voice channel would let `--synth-unison-sync` be replaced ([synth-lane-phases](synth-lane-phases.md)).
