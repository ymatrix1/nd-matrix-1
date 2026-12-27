# Synth switches on by default: factory sweep

- **Checked:** 2026-12-27, OS v1.66, release builds, Linux x86_64, `NS4_WAVE_TABLES` set to the v1.66 update file.
- **Sources (local, never committed):** factory backup `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, the v1.66 update file, `program_sweep` of `main` at `e6a25931` or later ("before") and of the branch merged with it ("after"), run in 8 shards (`--skip K --every 8`) to fit in 16 GB. Numbers: [data/synth-five-default-sweep.csv](data/synth-five-default-sweep.csv) (default mode).
- **Question:** what do `--synth-fw-fm`, `--synth-filter-drive`, `--synth-lfo-unipolar` and `--synth-stage3` move over the 384 factory programs when they are on by default ([D1595](../decisions/D1595-five-synth-switches-default.md)), do the opt-outs restore `main`, and why does `--synth-unison-sync` stay opt-in?

`program_sweep` plays notes 48, 55, 64 and 72 at velocity 100. Levels are RMS of that render. All numbers are EMPIRICAL (one deterministic run).

## 1. Health, 384 programs

| Check | Default before | Default after | Firmware mode before | Firmware mode after |
|---|---:|---:|---:|---:|
| Panics, NaN or Inf | 0 | 0 | 0 | 0 |
| Silent programs | 0 | 0 | 0 | 0 |
| Programs with clipped samples | 7 | 6 | 11 | 10 |
| Programs with clamped frames | 7 | 6 | 14 | 13 |

## 2. Level, default mode

| Move | Programs |
|---|---:|
| Statistics change at all | 182 |
| More than 0.5 dB | 99 (69 up, 30 down) |
| 3 dB or more | 33 (18 up, 15 down) |
| 6 dB or more | 14 (5 up, 9 down) |

## 3. Per switch

One opt-out at a time against all four on.

| Switch | Programs changed | Over 0.5 dB | 3 dB or more | 6 dB or more | Range of the switch, dB |
|---|---:|---:|---:|---:|---|
| `--synth-fw-fm` | 24 | 22 | 11 | 6 | -10.3 to 0.0 |
| `--synth-filter-drive` | 171 | 63 | 17 | 3 | -2.2 to +6.9 |
| `--synth-lfo-unipolar` | 31 | 7 | 2 | 0 | -1.0 to +3.8 |
| `--synth-stage3` | 37 | 21 | 7 | 5 | -8.4 to +17.5 |

Keeping the filter-off part of the Drive stage opt-in (`--synth-drive-filter-off`) changes the statistics of 54 programs, one of them by more than 0.5 dB (`Marcus Solo J3`, -3.8 dB).

## 4. Why `--synth-unison-sync` stays opt-in

[synth-lane-phases](synth-lane-phases.md) (2026-12-26, after the owner's approval) shows that the chip starts Unison voices in phase only on the first note after a load: the LLE reads +4.3, -1.2 and -0.9 dB (Unison 3 minus Unison 0, first 0.2 s) on notes 1 to 3, the switch reads +4.4 on all three. As a default it would raise the onset of later Unison notes by about 5 dB over the chip.

An earlier run of this sweep with the switch also on (against `5a650d32`) had it change 25 programs, 3 of them by 3 dB or more, up to +10.1 dB (`Short Chords`, `ZigZag Arp J3`).

## 5. Programs that move 3 dB or more

"Change" is after against before. A switch column is what that switch adds with the other three on; the columns do not have to sum to the change.

| Program | Change dB | fm | drive | unipolar | stage3 |
|---|---:|---:|---:|---:|---:|
| Bank D/Glow Chords Whl | +22.0 | +0.0 | +3.9 | +0.0 | +17.5 |
| Bank D/Danceflr Peak MW | +13.4 | +0.0 | +0.0 | +0.0 | +13.4 |
| Bank C/Gray Pad Whl | -11.8 | -7.7 | +0.0 | +0.0 | -1.2 |
| Bank E/Pillow Fight | -10.9 | -4.5 | +0.0 | +0.1 | -8.4 |
| Bank B/Dyn FM Keys | -9.1 | -9.1 | +0.0 | +0.0 | -0.1 |
| Bank B/FM Cloud Whl | -8.6 | -8.6 | +0.0 | +0.1 | +0.0 |
| Bank D/Rich FM Pad Whl | -8.0 | -10.3 | -0.4 | +0.0 | +0.4 |
| Bank D/Super Org Punch | -7.9 | +0.0 | +0.0 | +0.0 | -7.9 |
| Bank F/Synth Clarinet | -7.3 | -7.3 | +0.0 | +0.0 | +0.0 |
| Bank E/Statement Syn Bs | +6.9 | +0.0 | +6.9 | +0.0 | +0.0 |
| Bank D/Mirror Image Pad | -6.9 | +0.0 | -0.0 | +0.0 | -6.9 |
| Bank F/FM Keys Pad Whl | -6.8 | -6.7 | +0.0 | +0.0 | +0.0 |
| Bank E/Wet Funk Syn Bs | +6.6 | +0.0 | +6.6 | +0.0 | +0.0 |
| Bank A/80s Sci-Fi | +6.0 | +0.0 | +6.0 | +0.0 | +0.0 |
| Bank F/Hip split | -6.0 | -6.0 | -0.0 | +0.0 | +0.0 |
| Bank F/Analog Creature | +5.9 | +0.0 | +5.4 | +0.2 | +0.0 |
| Bank C/Digi Heaven | -5.8 | -5.9 | -0.0 | +0.0 | +0.0 |
| Bank D/Dramatic Opening | +5.6 | +0.0 | +1.4 | +3.8 | +0.0 |
| Bank D/Sundae Lead | +4.9 | +0.0 | +4.9 | +0.0 | +0.0 |
| Bank D/Space Bass | +4.6 | +0.0 | +4.6 | +0.0 | +0.0 |
| Bank A/Aeon Pad Whl | -4.5 | -1.8 | +0.3 | +0.0 | -0.8 |
| Bank A/4 Osc Funk Bass | +4.4 | +0.0 | +4.5 | -0.1 | +0.0 |
| Bank C/Gravity Pattern | +4.0 | +0.0 | +4.0 | +0.0 | +0.0 |
| Bank F/ZigZag Arp J3 | +3.9 | +0.0 | +3.9 | +0.0 | +0.0 |
| Bank E/J3 Split Special | +3.9 | +0.0 | +3.9 | +0.0 | +0.0 |
| Bank F/FM Harpies | -3.9 | -3.9 | +0.0 | +0.0 | +0.0 |
| Bank E/Big White Scape | +3.8 | +0.0 | +3.8 | +0.0 | +0.0 |
| Bank D/Trumpet Synth | +3.8 | +0.0 | +3.8 | +0.0 | +0.0 |
| Bank E/Classic Syn Bass | +3.6 | +0.0 | +3.6 | +0.0 | +0.0 |
| Bank C/Night Gaunts Whl | +3.5 | +0.0 | +3.5 | +0.0 | +0.0 |
| Bank C/Andromeda | +3.3 | +0.0 | +3.3 | +0.1 | +0.0 |
| Bank B/Chrome Layer | -3.1 | -3.5 | +0.8 | +0.0 | +0.0 |
| Bank D/Sidechain String | -3.1 | +0.0 | +0.0 | +0.0 | -3.1 |

## 6. Opt-outs restore `main`

| Check | Result |
|---|---|
| Sweep of the branch with the four `--legacy-synth-*` opt-outs against `main` | identical statistics, 384 of 384, both modes |

The byte comparison of `ns4 render-patch` WAVs made on 2026-12-26 (21 of 21 identical) was not repeated on the later `main`. The golden tests of the branch pass (`cargo test --workspace`).

## 7. CPU

`ns4 bench` (7 layers, 88 keys), five runs each, alternating: 75 to 78 % of one core before, 83 to 84 % after, leaving out one run where both read about 100 % (EMPIRICAL).

## 8. Against the LLE (2026-12-27)

One note (MIDI 60, velocity 100) per program, v1.66, the census oracle of [audio-remaining](audio-remaining.md) section 5 with every piano program through the SMP post stage, `NS4_WAVE_TABLES` named on the native side, one switch on at a time against `main` with all four off (`tools/lle_census_variants.py`). "Closer" and "further" count programs whose excess over the census limits (level 3 dB, colour 4 dB, tail 10 dB, width 10 dB) moves by more than 0.1.

| Switch | Moved | Closer | Further | Excess removed |
|---|---:|---:|---:|---:|
| `--synth-fw-fm` | 22 | 17 | 1 | 41.4 |
| `--synth-stage3` | 32 | 23 | 1 | 41.0 |
| `--synth-lfo-unipolar` | 17 | 8 | 6 | 17.2 |
| `--synth-filter-drive` | 77 | 28 | 29 | 1.9 |
| `--synth-unison-sync` | 0 | 0 | 0 | 0 |

The programs that get much quieter, at MIDI 60: the columns are native minus LLE with effects on, level and colour in dB, the four switches off and then on. The LLE host scale is unknown; the median level gap of a census run is 8.5 to 10 dB.

| Program | Level off | Level on | Colour off | Colour on | Switch that lowers it |
|---|---:|---:|---:|---:|---|
| Synth Clarinet | 15.5 | 8.3 | 35.9 | 2.3 | fw-fm |
| Dyn FM Keys | 14.8 | 5.6 | 16.7 | 3.0 | fw-fm |
| FM Cloud Whl | 14.2 | 4.3 | 13.5 | 2.9 | fw-fm |
| Rich FM Pad Whl | 10.3 | 7.1 | 16.3 | 5.5 | fw-fm |
| Gray Pad Whl | 13.5 | 5.2 | 14.5 | 11.8 | fw-fm, then stage3 |
| Pillow Fight | 16.1 | 10.5 | 8.9 | 4.6 | fw-fm and stage3 |
| Super Org Punch | 12.9 | 8.7 | 11.7 | 3.5 | stage3 |
| Mirror Image Pad | -0.9 | 4.8 | 11.1 | 7.5 | stage3 (louder at this note, quieter over the sweep's four notes) |

No port bug was found: each switch that lowers a level moves the colour toward the LLE too, and no constant was changed. The other notes of the sweep were not compared with the LLE. Without `NS4_WAVE_TABLES`, `stage3` raises `Super Org Punch` by 6 dB, away from the LLE: that program needs the update file either way.

## Implications

- The switches are not level neutral. `--synth-stage3` and `--synth-fw-fm` move the most per program, `--synth-filter-drive` moves the most programs, because the Ladder24 stage runs at Drive 0 too ([synth-filter-drive](synth-filter-drive.md)).
- The stage ran on a layer whose filter is off, with the curve of its stored filter type (ASSUMED), when these numbers were taken. Since 2026-12-26 that part is opt-in (section 8).
- The defaults cost about 7 points of one core on the worst case bench.

## Follow-ups

- Hardware levels of the programs in section 5.
- What the chip's drive stage does with the filter off.
- A unison start phase per voice channel would let `--synth-unison-sync` be replaced ([synth-lane-phases](synth-lane-phases.md)).
