# Plugin level against the standalone, the core, the tags and the LLE

- **Checked:** 2026-12-27, `main` at `ed88c30e`, OS v1.66.
- **Sources (local, never committed):** the factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b` and the OS update file (also `NS4_WAVE_TABLES`). Temporary harnesses, not committed, drove the three paths. Numbers and program names only (D20, D128).
- **Question:** the owner reports that the plugin sounds much quieter overall than the recordings. Is there a plugin-only loss, a change between releases, or a gap against the firmware?

All values are EMPIRICAL: one run each. Loudness is BS.1770 integrated (`pyloudnorm`).

## 1. Plugin, standalone and core

32 factory programs (every 12th), velocity 40, 100 and 127, chord C3 G3 E4 C5 held 1.5 s of 2.5 s, 48 kHz. Core = `Stage4Engine` with `FirmwareOptions` defaults; standalone = the real `AudioCallback`; plugin = `Plugin::process`.

| Path, velocity 100 | Median peak dBFS | Median RMS dBFS | Median LUFS |
|---|---:|---:|---:|
| core | -8.5 | -24.7 | -21.0 |
| standalone | -9.9 | -26.1 | -22.4 |
| plugin before the fix | -8.5 | -25.2 | -21.7 |

| Difference in LUFS | Result |
|---|---|
| standalone minus core | -1.41 (the standalone master 0.85); -1.11 on one program |
| plugin minus core, before | 12 of 32 programs differ; -23.0 (velocity 100) and -33.0 (velocity 40) on `Farfisa II`; highest +2.9 |
| plugin minus core, after the fix, core at the plugin's 120 BPM | 30 of 32 bit identical; 2 differ, -0.8 to +1.1 (cause not found) |

- **Cause (VERIFIED by test):** the plugin engine never applied `FirmwareOptions::default()`. Without firmware routing a section that is on with no stored layer lost its layer A (D73). `firmware_defaults_tests.rs` fails without the fix.
- The comparison above used `FirmwareOptions::default()` in both the core and the plugin, which leaves the file-backed switches off, so it does not show parity with the standalone or the CLI when an OS update file is set. The plugin now takes `FirmwareOptions::from_args` (D1925); the table was not measured again.
- The plugin writes its tempo parameter (or the host tempo) over the program's tempo. This is by design and changes tempo-synced programs.
- With no program loaded, plugin and standalone defaults differ by 0.3 dB (organ and synth chord, 44.1 kHz).

## 2. Releases

48 programs (every 8th), medians over all of them. The change is per program.

| Velocity 100 | v0.1.16 | v0.1.17 | v0.1.19 |
|---|---:|---:|---:|
| Median peak dBFS | -8.8 | -8.7 | -9.8 |
| Median RMS dBFS | -25.4 | -25.0 | -26.3 |
| Median LUFS | -21.9 | -20.9 | -22.5 |
| Mean LUFS | -21.8 | -21.0 | -22.2 |

These renders use the core, not the plugin. From v0.1.16 to v0.1.17 no program got more than 3 dB quieter and 5 got more than 3 dB louder. From v0.1.17 to v0.1.19, 14 got more than 3 dB quieter and 6 louder.

Bisection over first-parent merges, 11 programs that moved, velocity 100, steps of 0.7 dB or more:

| Range | Pull request | Change in LUFS on the programs tried |
|---|---|---|
| 0.1.16 to 0.1.17 | #1302 filter envelope on Ladder24 | +2.5 (one) |
| | #1314 ported switches on | -1.4 to +4.4 |
| | #1330 firmware reverb pointer words | +3.6 (one) |
| 0.1.17 to 0.1.19 | **#1486 (D1486) piano and organ level, accepted by the owner; first in v0.1.18** | **-2.6 to -7.1** |
| | #1594 key-up level and Dyn Comp | +1.3 to +1.7 |
| | #1595 synth switches | +1.9 to +4.6 |
| | #1598 Farfisa level, soft percussion | +1.4 (one) |
| | #1666 stage Unison | +3.8, +7.7 |
| | #1678 synth W17 | -0.9, +1.0 |
| | #1725 synth reverb call rate | +1.1 (one) |
| | #1726 piano hold decay, String Res | -1.4 (one) |
| | #1760 key-up level opt-in again | -1.3 to -3.5 |

The only large drop is D1486. No unintended drop was found in this sample. A step below 0.7 dB, or a program outside the sample, can be missed.

## 3. Native against the LLE

`tools/lle_piano_organ_balance.py`, run again here (note 60, held RMS, DAC terms).

| Part | Native minus LLE, dB | n |
|---|---|---:|
| Piano (3 programs x velocity 64, 100, 127) | mean +0.01, SD 0.02 | 9 |
| Vox | -0.19, +0.06 | 2 |
| Pipe | -0.72 to +0.81 | 4 (2 silent in the LLE, left out) |
| B3 | -2.9, -3.7 | 2 |
| Farfisa | +7.8 | 1 |
| Synth (quoted, not run again: [absolute-level-tail-filter-vs-lle](absolute-level-tail-filter-vs-lle.md)) | median +4.4 (native louder) | 114 |

The native piano and organ are at the firmware level (B3 3 dB under). The native synth is above it. The LLE is not the instrument.

## 4. What the videos can tell

- Video audio is loudness normalised or mastered, and the Stage 4 has no USB audio. A video gives **no absolute level**, so "quieter than the recording" cannot prove or disprove a gain error.
- A video can compare programs or layers **within itself**, if its gain did not change.
- The analog output stage is not in the OS file (OQ86).

## 5. Standalone at master maximum, against a hardware video

The owner tests the standalone and hears it as quiet with the master at maximum (relayed by the coordinating session).

**Output path (code read).** The master knob is a linear gain `0..1` (`SetMasterVolume` clamps to 1.0), default 0.85. Maximum is unity: it cannot boost, and it is only 1.4 dB above the default. After it, the callback writes f32 samples to channels 1 and 2 of the device with no further gain. MIDI CC7 from a controller lowers the level on top of the knob (firmware taper, CC7 = 100 is -5.2 dB). The owner's `config.json`, MIDI input and operating system mixer were not available.

**Measured.** The real `AudioCallback` at 48 kHz, chord C3 G3 E4 C5, against the Muziekbundel Bank A factory demo (YouTube `z0UQuhlwkWI`, from 192 s; local only, numbers only). Programs were read from the keyboard display in the video; 47 were rendered (3 names not matched).

| Signal, median over programs | Peak dBFS | RMS dBFS | LUFS |
|---|---:|---:|---:|
| Video segments | -0.2 | -17.7 | -14.7 |
| App, velocity 64, master max | -14.3 | -30.1 | -26.9 |
| App, velocity 100, master max | -8.9 | -25.8 | -22.3 |
| App, velocity 127, master max | -6.8 | -23.7 | -20.0 |
| App, velocity 100, master default | -10.3 | -27.3 | -23.7 |

The whole demo part of the video is -14.0 LUFS with peaks at full scale.

- As played back, the app is about 5 to 12 LU quieter than this video (velocity 127 to 64). This is what a listener compares.
- It is **not** evidence of a gain error: the video is mastered to the usual streaming loudness, and its recording gain is unknown.
- Program to program differences could not be checked: the notes played in the video are not known. With a fixed chord the correlation is 0.18 and the difference has an SD of 3.9 dB, which says nothing either way.

## Follow-ups

- Find the cause of the 2 programs that still differ in the plugin.
- A calibrated line recording of the keyboard at a known master position (OQ86).
