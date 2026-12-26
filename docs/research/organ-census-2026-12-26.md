# Organ census against the LLE, 2026-12-26

- **Checked:** 2026-12-26
- **Sources (local, never committed):** factory bank v1.66, OS v1.66 update file (`NS4_WAVE_TABLES`, `NS4_LESLIE_TAIL`), `lle_census_native` and `lle_engine_run` (full ARM and SHARC, `--keep-boot-ports`), `main` after #1486.
- **Question:** how far is the native organ from the firmware, per program, and which of the open organ beans still hold?

## 1. Method

Organ layers only (`--organ-only`), effects off, rotary as programmed, note 60, velocity 100. Cells are **level / colour** in dB: level is native minus LLE held RMS (87.5 to 237.5 ms) in DAC terms (host WAV + 6.02 dB); colour as in [organ-dry-gap-by-model](organ-dry-gap-by-model.md). The 27 factory programs whose organ layer A is enabled and sounds in the oracle. EMPIRICAL (run).

Columns: **default** (the 0.7 Soft dip, the default before D1598a), **soft dry** (the default now), **firmware path** (`--b3-processor on --b3-scanner on --leslie firmware`, opt-in).

## 2. Medians (absolute level / colour)

| Set | Programs | default | soft dry | firmware path |
|---|---:|---:|---:|---:|
| B3, rotary on | 18 | 3.4 / 8.4 | 3.4 / 8.4 | 0.9 / 3.0 |
| B3, rotary off | 2 | 4.2 / 4.9 | 2.9 / 4.7 | 1.9 / 1.9 |
| Vox | 2 | 0.0 / 2.1 | 0.0 / 2.1 | 0.0 / 2.1 |
| Pipe1 / Pipe2 | 4 | 0.7 / 0.0 | 0.7 / 0.0 | 0.7 / 0.0 |

## 3. Per program

| Program | Model A | Rotary | default | soft dry | firmware path |
|---|---|---|---:|---:|---:|
| B3 Chords n Solo | B3 | on | -1.6 / 6.8 | -1.6 / 6.8 | +1.0 / 4.5 |
| B3 Jazz Split | B3 | on | -4.0 / 2.6 | -1.1 / 3.1 | -1.8 / 3.4 |
| B3 Old Forest | B3 | off | -4.9 / 2.5 | -2.2 / 2.2 | -2.5 / 2.9 |
| B3 Praise Split | B3 | on | -5.9 / 8.8 | -5.9 / 8.8 | -0.5 / 0.8 |
| B3 Shade | B3 | on | +1.8 / 13.2 | +4.1 / 12.0 | -4.8 / 10.0 |
| NS4 Palette | B3 | on | -3.4 / 10.9 | -3.4 / 10.9 | -0.8 / 0.8 |
| Space Drama II | Pipe2 | off | -0.7 / 0.0 | -0.7 / 0.0 | -0.7 / 0.0 |
| The Gospel II | B3 | on | -3.4 / 11.3 | -3.4 / 11.3 | -0.7 / 1.0 |
| Tiny Transistor | Farfisa | off | +7.9 / 21.6 | +7.9 / 21.6 | +7.9 / 21.6 |
| Vintage Vox J3 | Vox | off | -0.0 / 0.1 | -0.0 / 0.1 | -0.0 / 0.1 |
| B3 Bassline | B3 | on | -2.1 / 3.5 | +0.2 / 3.2 | -1.1 / 3.9 |
| B3 Dual Samba | B3 | on | -2.4 / 8.4 | -2.4 / 8.4 | +1.4 / 4.8 |
| Cathedral Pipes | Pipe2 | off | -0.5 / 0.2 | -0.5 / 0.2 | -0.5 / 0.2 |
| Solo n Walk B3 | B3 | on | -3.0 / 11.1 | +0.1 / 11.7 | -4.6 / 9.3 |
| B3 70s Rock | B3 | on | +4.3 / 13.4 | +4.3 / 13.4 | -3.6 / 10.7 |
| B3 Reggae | B3 | on | -0.3 / 7.4 | -0.3 / 7.4 | -0.0 / 1.2 |
| Door Knob | Vox | off | -0.0 / 4.1 | -0.0 / 4.1 | -0.0 / 4.1 |
| Rehearsal Pipes | Pipe1 | off | -0.7 / 0.0 | -0.7 / 0.0 | -0.7 / 0.0 |
| Windhoek B3 II | B3 | on | +0.8 / 3.6 | +0.8 / 3.6 | -0.2 / 2.7 |
| B3 Squabble | B3 | on | -5.1 / 7.2 | -5.1 / 7.2 | +0.1 / 1.0 |
| B3 Synth Layer | B3 | on | -10.8 / 7.3 | -10.8 / 7.3 | -3.4 / 3.8 |
| Church Layer 1 | B3 | on | -5.4 / 8.4 | -5.4 / 8.4 | -0.3 / 0.7 |
| Ready ta Scream | B3 | on | +3.1 / 10.4 | +3.1 / 10.4 | -2.5 / 9.2 |
| Vibra Spin Whl | B3 | off | -3.5 / 7.2 | -3.5 / 7.2 | -1.2 / 0.9 |
| 90s Organ | Pipe1 | off | -0.7 / 0.0 | -0.7 / 0.0 | -0.7 / 0.0 |
| B3 Meditation II | B3 | on | -3.7 / 5.2 | -3.7 / 5.2 | -0.8 / 1.2 |
| B3 Praise Bass | B3 | on | -4.2 / 9.4 | -4.2 / 9.4 | -0.3 / 1.8 |

## 4. Cause per gap

| Gap | Cause | State |
|---|---|---|
| Vox `Door Knob` at 4.1 dB colour (0.1 below 9 kHz) | the oracle folds content above 10,850 Hz ([organ-dry-gap-by-model](organ-dry-gap-by-model.md)) | oracle, not native |
| Vox and Pipe level | none: within 1 dB | closed |
| B3 on the default path, colour with the rotary on | the engine rotary and the tail tables stand in for the processor and Leslie | the firmware path closes it; opt-in for CPU |
| `B3 Shade`, `B3 70s Rock`, `Ready ta Scream`, `Solo n Walk B3` on the firmware path | Leslie drive: the organ level entering the drive stage ([leslie-cab-tables](leslie-cab-tables.md) section 3) | open |
| `B3 Dual Samba` | octave limit and Leslie ([organ-octave-limit](organ-octave-limit.md)) | open |
| Farfisa | own stage, [organ-farfisa-tab-law](organ-farfisa-tab-law.md) | opt-in, -1.3 and +0.0 dB |

## 5. The Soft dry flip over the whole bank (D1598a)

`program_sweep` over all 384 programs, the same binary with and without `--legacy-b3-percussion-soft-dry`, both modes, `NS4_WAVE_TABLES` set. EMPIRICAL (run).

| Mode | Programs that change | Over 0.5 dB | NaN / Inf, new silence | Clamped frames, before to after |
|---|---:|---:|---|---|
| engine default | 5 | 4 (+0.57 to +1.50 dB, whole program) | none | 654 to 654 |
| `--firmware-all --firmware-routing` | 5 | 3 (+1.34 to +2.12 dB) | none | 3298 to 6382, in `B3 Shade` (1942 to 5020, already clipping) and `Solo n Walk B3` (13 to 19) |

The five are the B3 programs with Soft percussion on either layer: `B3 Old Forest`, `B3 Jazz Split`, `B3 Shade`, `B3 Bassline`, `Solo n Walk B3`.

Renders (`ns4 render-patch`, notes 48, 64, 67, 72, velocity 90, 4 s, released at 3 s, whole render RMS in dB):

| Program | 0.7 dip (legacy) | default | Change |
|---|---:|---:|---:|
| B3 Old Forest | -26.2 | -24.1 | +2.1 |
| B3 Jazz Split | -26.1 | -24.0 | +2.0 |
| B3 Shade | -20.1 | -18.3 | +1.8 |
| B3 Bassline | -21.7 | -21.2 | +0.5 |
| Solo n Walk B3 | -14.5 | -14.2 | +0.3 |

## Implications

- The firmware path is the closest B3 on colour. Making it the default is a CPU decision: the B3 processor and the firmware Leslie do not fit the 0.8 ms block budget.

## Follow-ups

1. The organ level entering the Leslie drive.
2. Programs whose only organ layer is B (`Farfisa II` among them) are not in the table.
