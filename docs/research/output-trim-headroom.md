# Output trim: headroom and limiter effect

- **Checked:** 2026-12-27, `main` at `ed88c30e`, OS v1.66.
- **Sources (local, never committed):** the factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (every 8th `.ns4p`), the OS update file as `NS4_WAVE_TABLES`. Numbers only (D20, D128).
- **Question:** how far can the output trim raise the level before the limiter works?

Render: nord-core, `FirmwareOptions` defaults, limiter on, 48 kHz, chord C3 G3 E4 C5 held 1.5 s of 2.5 s, one temporary harness (not committed). The run was stopped by the machine's memory limit after 26 of the 48 sampled programs, so every row has n = 26 (25 where one render was silent). All values are EMPIRICAL.

| Velocity | Trim dB | Median peak dBFS | Programs limited | RMS gain, median / worst dB | Limited frames |
|---:|---:|---:|---:|---:|---:|
| 100 | 0 | -10.5 | 1 / 26 | 0 / 0 | 121 |
| 100 | +3 | -7.5 | 2 / 26 | +3.00 / +0.64 | 2,293 |
| 100 | +6 | -4.5 | 6 / 26 | +6.00 / +1.00 | 10,801 |
| 100 | +9 | -1.5 | 10 / 26 | +9.00 / +1.18 | 30,696 |
| 100 | +12 | 0.0 | 17 / 26 | +11.69 / +1.36 | 77,322 |
| 127 | 0 | -6.8 | 1 / 26 | 0 / 0 | 121 |
| 127 | +3 | -3.8 | 5 / 26 | +3.00 / +0.64 | 2,329 |
| 127 | +6 | -0.8 | 10 / 26 | +6.00 / +1.00 | 11,903 |
| 127 | +9 | 0.0 | 15 / 25 | +8.50 / +1.18 | 38,025 |
| 127 | +12 | 0.0 | 20 / 25 | +10.41 / +1.36 | 99,532 |

## Implications

- +3 dB touches few programs; +6 dB limits about a quarter (velocity 100) to 40 % (velocity 127) of them.
- A program that already peaks at full scale gains about 1 dB or less whatever the trim says (worst column).
- The default stays 0 dB: the measured level is the firmware's.

## Follow-ups

- Repeat over all 384 programs on a machine with more memory.
