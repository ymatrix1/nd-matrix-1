# Organ dry colour, native against the LLE, by model

**Checked:** 2026-12-23, `main` at `c771bc256` plus this change. **Sources (local, never committed):** the factory bank `.ns4b` v1.66, the v1.66 OS update file (`NS4_WAVE_TABLES`), the LLE (`lle_engine_run`, full ARM and SHARC, chips PNO, ORG, FX). **Question:** how far is the native organ from the firmware, per model, and what explains it?

## Method

| Item | Value |
|---|---|
| Programs | the 38 factory programs with a sounding organ; piano and synth layers muted (`lle_census_native --organ-only`) |
| Note | 60, velocity 100, on at tick 1500, off at tick 9500, 14,000 ticks |
| Signal | dry: effect slots off on both sides. Rotary / Leslie stays as the program sets it |
| Metric | third-octave colour of `tools/lle_census_audio.py` (mean absolute gap over the bands within 45 dB of the oracle's top band), dB. `c9` = the same below 9 kHz |
| Scored | 33 programs; 5 are silent in the oracle (`Ballad Layer Whl`, `Wormhole Organ`, `Nox Split`, `24 Frames J3`, `J3 Grand Layers`) |

The native default render changes when `NS4_WAVE_TABLES` is set (tables are loaded from the file), so every run here sets it. `B3 Bassline` scores 10.6 dB without it and 7.7 dB with it.

## Result by model (medians, dB)

| Model | Programs | Default | Best opt-in | Options | `c9` default, best |
|---|---|---|---|---|---|
| Pipe1 | 2 | 3.9 | 3.9 | none needed | 0.0, 0.0 |
| Vox | 7 | 4.2 | 4.2 | none needed | 0.7, 0.7 |
| Pipe2 | 2 | 16.1 | **3.1** | `--pipe2-wave on` (new) | 15.1, 1.3 |
| Farfisa | 2 | 20.1 | **6.7** | `--tone-source farfisa --farfisa-processor on` | 19.4, 5.4 |
| B3 | 17 | 10.8 | 9.3 | `--b3-processor on --b3-scanner on` | 9.7, 7.1 |
| B3 with a B3 Bass layer | 3 | 10.3 | 6.5 | the B3 options and `--leslie firmware` | 9.3, 3.8 |

`--leslie firmware` with the B3 options gives 9.5 for the B3 row: it helps some programs and worsens others.

## B3 with the rotary off on both sides (medians, dB)

| Set | Programs | Default | `--b3-processor on` | and `--b3-scanner on` | `c9` of the last |
|---|---|---|---|---|---|
| B3 | 15 | 8.3 | 8.2 | **5.4** | 2.8 |
| B3 with a B3 Bass layer | 3 | 7.2 | 7.3 | **4.8** | 1.9 |

Programs: the 21 factory `B3` programs with rotary on (18 sound in the oracle), with `rotary_enabled` cleared in the organ-only copy for this run only (a local edit, not a tool option).

## Per program, rotary as programmed (dB)

| Program | Model | Default | `--b3-processor` + `--b3-scanner` | and `--leslie firmware` |
|---|---|---|---|---|
| B3 Chords n Solo | B3 | 11.5 | 5.2 | 6.1 |
| B3 Jazz Split | B3 | 6.9 | 4.8 | 6.2 |
| B3 Old Forest | B3 | 4.7 | 5.2 | 5.2 |
| B3 Praise Split | B3 | 14.3 | 10.9 | 10.9 |
| B3 Shade | B3 | 9.5 | 11.2 | 13.3 |
| NS4 Palette | B3 | 15.2 | 10.4 | 9.6 |
| The Gospel II | B3 | 15.5 | 10.7 | 10.0 |
| B3 Dual Samba | B3 | 21.8 | 22.5 | 20.9 |
| B3 70s Rock | B3 | 13.4 | 13.3 | 14.6 |
| B3 Reggae | B3 | 10.8 | 6.9 | 8.4 |
| Windhoek B3 II | B3 | 5.7 | 5.7 | 7.5 |
| B3 Squabble | B3 | 12.2 | 9.3 | 9.4 |
| B3 Synth Layer | B3 | 10.0 | 7.6 | 9.5 |
| Church Layer 1 | B3 | 13.7 | 10.6 | 9.9 |
| Ready ta Scream | B3 | 8.8 | 9.2 | 12.7 |
| Vibra Spin Whl | B3 | 10.6 | 5.1 | 5.1 |
| B3 Meditation II | B3 | 10.1 | 10.0 | 7.5 |
| B3 Bassline | B3 + Bass | 7.7 | 7.5 | 6.5 |
| Solo n Walk B3 | B3 + Bass | 10.3 | 9.0 | 11.9 |
| B3 Praise Bass | B3 + Bass | 11.5 | 6.7 | 6.4 |

| Program | Model | Default | Model option |
|---|---|---|---|
| Space Drama II | Pipe2 | 18.3 | 3.6 |
| Cathedral Pipes | Pipe2 | 13.9 | 2.6 |
| Tiny Transistor | Farfisa | 22.2 | 7.0 |
| Farfisa II | Farfisa | 18.1 | 6.4 |
| Rehearsal Pipes | Pipe1 | 3.8 | none |
| 90s Organ | Pipe1 | 4.0 | none |
| Vintage Vox J3, Vox Inna Gadda, Vox DC5 | Vox | 1.2 to 1.4 | none |
| Door Knob, Vox Im Down, Vox Rising Sun, Vox Like Me | Vox | 4.2 to 5.3 | none |

## What explained the difference

| Finding | Status |
|---|---|
| Pipe2 reads the `y` column of the bank's wave table; the native engine played the `x` wave of Pipe1. Ported as `--pipe2-wave on` | VERIFIED (run): partials within about 1 dB of the oracle, Pipe1 unchanged |
| The B3 stage cut both weight windows at the Bass limits (56 and 68 words). The B3 processor reads 80 of each. Drawbar 9 of key 60 (word 60) was silent. Fixed; `b3-fw-keys.csv` rebuilt from our own ARM capture: 0 rows changed, rows only added | VERIFIED (run) |
| Farfisa is covered by the two existing opt-ins | VERIFIED (run) |
| Vox and Pipe1 differ only above 9 kHz, where the oracle renders have images around a quarter of the sample rate | EMPIRICAL (harness effect, not attributed) |

## What is left

| Item | Evidence | State |
|---|---|---|
| Rotary / Leslie | B3 median 5.4 dB with the rotary off, 9.3 to 9.5 dB as programmed, with either Leslie model | open: the rotor phase of the two runs is not aligned, so phase and model are not separated |
| Vibrato / chorus | rotary off, B3 options on: 6 programs without vibrato 4.2 dB, 12 with vibrato 6.0 dB | open |
| Organ octave shift | the firmware limits it (below) | open, OQ95 |
| `B3 Dual Samba` | 21 dB in every mode; both layers store +2 and play +1 in the LLE at note 60 | the octave limit, OQ95 |

### The firmware limits the organ octave shift

Probe: copies of `B3 Dual Samba` with a stored shift of -6..+6 (the file field is wider than the -2..+2 the parser keeps), played by the LLE.

| Split | Note | Stored shift | Shift heard |
|---|---|---|---|
| off (one layer, 8' only, no vibrato, no rotary) | 48 to 84 | -2, -1, 0, +1, +2 | -1, -1, 0, +1, +1 |
| off | 36 | -2, -1, 0, +1, +2 | 0, 0, 0, +1, +1 (lowest key) |
| on, point 60 | 48, 55, 59 (lower zone) | +2, +3 | +2, +3 |
| on, point 60 | 60, 61, 67 (upper zone) | +2, +3 | +1 |
| on, point 72 | 60 (lower zone) | +2 | +2 |

So the limit depends on the zone of the key. The native engine applies the stored shift (-2..+2) to every key. The rule per zone is not derived from the ARM, so nothing was ported.

## Reproduce

```bash
cargo run --release -p nord-tools --bin lle_census_native -- "$BACKUP" "$WORK" --event 1500:on:60:100 --event 9500:off:60 --ticks 14000 --organ-only --tag .p2 --pipe2-wave on
```

The oracle side is `tools/lle_full_census.py` (`run_oracle`, variant `dry`) over the same `index.jsonl`; the score is `lle_census_audio.compare`.

## Implications

- The organ defaults and `render_hash` are unchanged; every gain above needs an option.
- Pipe2 and Farfisa are within 7 dB of the firmware with their options. The B3 is not: its remaining gap is in the Leslie, the vibrato and the split octave rule.

## Follow-ups

1. OQ95: the ARM routine that limits the organ octave shift per zone.
2. Align the rotor phase (or compare over several rotor turns) before attributing the B3 rotary gap.
3. B3 vibrato / chorus depth against the oracle.
