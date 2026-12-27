# `--synth-p oracle-rows`: factory sweep

- **Checked:** 2026-12-27, OS v1.66, release builds, Linux x86_64, `NS4_WAVE_TABLES` set to the v1.66 update file.
- **Sources (local, never committed):** factory backup `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, the v1.66 update file, `program_sweep` of `main` at `05a22400` with and without `--synth-p oracle-rows` (8 shards, `--skip K --every 8`). Numbers: [data/synth-p-oracle-rows-sweep.csv](data/synth-p-oracle-rows-sweep.csv) (default mode).
- **Question:** what does `--synth-p oracle-rows` move over the 384 factory programs (bean `ns4-k7qd`)?

`program_sweep` plays notes 48, 55, 64 and 72 at velocity 100. Levels are RMS of that render. All numbers are EMPIRICAL (one deterministic run). No comparison with the LLE or with hardware was made here.

## Health

| Check | Default | With the rows | Firmware mode | Firmware mode with the rows |
|---|---:|---:|---:|---:|
| Panics | 0 | 0 | 0 | 0 |
| NaN or Inf | 0 | 0 | 0 | 0 |
| Silent programs | 0 | 0 | 0 | 0 |
| Programs with clipped samples | 2 | 1 | 6 | 5 |
| Programs with clamped frames | 3 | 2 | 9 | 8 |

## Level, default mode

| Move | Programs |
|---|---:|
| Statistics change at all | 116 |
| More than 0.5 dB | 95 (0 up, 95 down) |
| 3 dB or more | 57 (0 up, 57 down) |
| 6 dB or more | 33 (0 up, 33 down) |

## Largest moves

| Program | Change dB |
|---|---:|
| Bank D/Rose Synth Piano | -8.0 |
| Bank C/PWM Strings | -8.0 |
| Bank E/Cut Trough Lead | -8.0 |
| Bank E/Flammable AT | -8.0 |
| Bank F/5th Poly Arp | -8.0 |
| Bank F/Analog PWM | -8.0 |
| Bank E/Square Shape Pad | -8.0 |
| Bank E/Turtle Lead | -8.0 |
| Bank D/Hera Pad Whl | -8.0 |
| Bank B/PWM Pan Pad | -8.0 |
| Bank B/Unity Whl | -7.8 |
| Bank D/PWM and Noise | -7.8 |
| Bank C/Night Gaunts Whl | -7.8 |
| Bank C/Santoor Pluck | -7.8 |
| Bank A/Dual Gates | -7.6 |
| Bank A/80s Sci-Fi | -7.5 |
| Bank B/Warm Syn Brass | -7.5 |
| Bank C/Dyn Octave Pad | -7.5 |
| Bank E/Widthh | -7.5 |
| Bank C/Andromeda | -7.5 |

## Implications

- The sweep alone does not decide the default: every program that moves by more than 0.5 dB gets quieter, and the sweep cannot say whether that is closer to the hardware. `ns4-k7qd` leaves `oracle-rows` to the owner with hardware clips.

## Follow-ups

- Level of the moved programs against the LLE and the 17 hardware clips.
