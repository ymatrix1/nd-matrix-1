# A forum B3 preset with its hardware recording: core, firmware processor and LLE

- **Checked:** 2026-12-26
- **Sources (local, never committed):** an `.ns4o` and a 15.8 s MP3 (256 kbps, 44.1 kHz stereo) of a Stage 4 playing it, from Nord User Forum thread t=23897, supplied by the owner; OS v1.66 update file (`NS4_WAVE_TABLES`); `ns4 render-patch` at `639250c0` and at `1d625845`; `lle_engine_run` (chips FX, PNO, ORG). Derived numbers only.
- **Question:** with exact settings, how do the core, the firmware code and the recording differ, and does the recording decide the Soft percussion behaviour of [organ-percussion-soft-dry](organ-percussion-soft-dry.md)?

Tags: every figure below is **EMPIRICAL** (one lossy recording, hand-fitted note times, throwaway analysis scripts that are not tracked) unless marked otherwise.

## 1. Short answer

| Item | Result |
|---|---|
| Vibrato / chorus | The recording is C2 (C1 is the next nearest, V1 does not fit). The file's type bits read V1. The firmware scanner (`--b3-scanner-only on`) set to C2 matches |
| Key click | The recording's onsets match the render **without** the native click. With it, onsets are 9 to 16 dB too strong, and it makes most of the excess above 2.5 kHz |
| Rotary | The file says Slow. Stereo width and the lack of a rotor-rate level swing fit a stopped rotor better. Not proven |
| Drawbar balance, upper manual | 16', 5 1/3', 4' within 3 dB of the core; 1 1/3' is 7 dB stronger in the recording |
| Drawbar balance, lower manual | 4' and 2 2/3' differ by 10 to 13 dB, and by note. Cause not found |
| Soft percussion, old against new | **Cannot tell** from this recording. The ARM words for this preset give the new behaviour (no dip) |
| LLE | `lle_engine_run` did not respond to the drawbar registration, so it is not a reference for this preset (section 8) |

## 2. The preset

Schema `0x00C9`, older than the `0x00CD` of OS v1.66. The file is authoritative over the thread's description (its lower registration has one digit too many).

| Setting | Upper manual (layer A) | Lower manual (layer B) |
|---|---|---|
| Model, enabled, level, octave | B3, on, 127, 0 | B3, on, 127, 0 |
| Drawbars | `888600030` | `006650000` |
| Vibrato / chorus switch | on | on |
| Percussion | on, Soft, Fast, Third | off |

| Section setting | Value |
|---|---|
| Vibrato type bits (B3 / Vox / Farfisa) | 0 / 0 / 0 (V1) |
| Rotary | on, Slow, drive 2.52 of 10 |
| Effects | reverb on (Stage, amount 0.15); Amp/EQ (drive), compressor, delay, Mod 1 and Mod 2 off |
| Scene masks | scene I both layers, scene II layer B |

Why the type bits read V1 is not established. All three type fields are zero, while a v1.66 default is (C3, V3, 3). An older layout that did not write them, or a panel change after the file was saved, would both explain it. The v1.66 handling of a `0x00C9` preset was not traced.

## 3. Played notes

Times in seconds, about 0.05 s accurate. Upper manual notes are keys (8' pitch). No sustain or swell movement can be identified; B3 has no sustain, and the lower manual plays single bass notes, not pedals in the bass-pedal sense.

| Time | Upper manual | Time | Lower manual |
|---|---|---|---|
| 0.05 to 0.97 | A4, A#4 stab; B4, D5, E5 legato | 0.98 to 1.96 | G2 |
| 0.97 to 3.87 | F4 B4 D5 | 1.96 to 2.93 | B2 |
| 3.90 to 4.82 | run D5, D#5, E5, G5, A5 | 2.93 to 3.90 | D2 |
| 4.85 to 7.84 | A#4 E5 G5 | 3.90 to 5.93 | C#2, then C2 at 4.87 |
| 7.90 to 8.90 | A4, C5, B4, D5, E5 | 5.93 to 8.86 | A#2, A2 at 6.96, G#2 at 7.97 |
| 8.93 to 10.88 | F4 B4 D5 | 8.94 to 10.90 | G2 |
| 10.93 to 12.82 | F#4 C5 D#5 | 10.92 to 12.83 | G#2 (D#2 at 12.25) |
| 12.89 to 14.55 | F4 B4 D5 | 12.85 to 14.35 | G2 |
| 14.65 to 15.55 | glissando (not compared) | | |

Renders: the organ block put into a program split at C4 (upper on layer A, lower on layer B), velocity 100, `--firmware-routing`.

## 4. Vibrato / chorus

Sustained 8' and 16' partials of the four held chords; median over partials.

| Source | Level modulation (depth, rate) | Pitch swing (cents, rate) |
|---|---|---|
| Recording | 0.147, 7.00 Hz | 6.8, 7.00 Hz |
| Firmware scanner C2, rotor stopped | 0.097, 6.97 Hz | 7.2, 6.97 Hz |
| Firmware scanner C1, rotor stopped | 0.049 | 5.3 |
| Firmware scanner V1, rotor stopped (the file's bits) | 0.014 | 11.7 |
| Default native scanner, V1, rotor slow | 0.02 | 24.7 |
| Default native scanner, C2, rotor slow | 0.445 | 18.0 |

The default native C2 scanner is about 2.5 to 3 times too deep against this recording, the gap [organ-b3-scanner-only](organ-b3-scanner-only.md) found against the LLE (there 5.2 dB of colour). Nothing was tuned.

## 5. Drawbar balance and colour

Upper manual, dB against the same note's 8', median of 20 to 27 lines. Render: C2, firmware scanner, click off, rotor stopped.

| Drawbar (position) | Recording | Render | Nominal |
|---|---:|---:|---:|
| 16' (8) | +3.4 | +0.4 | 0 |
| 5 1/3' (8) | -1.7 | -2.9 | 0 |
| 4' (6) | -12.3 | -12.2 | -6 |
| 1 1/3' (3) | -25.5 | -32.9 | -15 |

Lower manual, against the upper 8':

| Drawbar (position) | Recording | Render |
|---|---:|---:|
| 8' (6) | -2.2 | -7.6 |
| 4' (6) | -14.7 | -4.6 |
| 2 2/3' (5) | -14.0 | -0.6 |

The render's lower 4' is +3 dB against its own 8' on every bass note. The recording's runs from -18 to +3 dB by note (B2 and D2 agree with the render). A cabinet or room response, or a registration changed by hand after saving, could do this; neither is shown.

Third-octave level against the 250 to 500 Hz sum, render minus recording (same render):

| Band | 100 to 125 Hz | 160 to 250 Hz | 800 to 1000 Hz | 1.6 to 2.5 kHz | 3.15 to 6.3 kHz | 8 to 10 kHz |
|---|---:|---:|---:|---:|---:|---:|
| dB | -4 to -8 | -2 to -6 | -5 to -6 | -6 to -8 | -6 to +1 | +8 |

With the click on, the render is 11 to 22 dB over the recording from 4 to 6.3 kHz.

## 6. Key click

Peak 5 ms level at five chord onsets, minus the sustained level of the same band (median, dB).

| Band | Recording | Render, click on (default) | Render, `--organ-key-click off` |
|---|---:|---:|---:|
| 1 to 2 kHz | 7.8 | 17.0 | 8.9 |
| 2.5 to 4 kHz | 7.7 | 21.7 | 8.4 |
| 2 to 8 kHz | 7.4 | 23.0 | 14.7 |

The renders were passed through a 256 kbps MP3 round trip first; the figures move by 0.1 dB at most. Cause: the firmware sets up no noise source for a B3 key-down, only weight words ([organ-bleed-click](organ-bleed-click.md) section 4, VERIFIED there). The native burst is ASSUMED (TD-04). This is the second reference against it after [organ-hf-gap](organ-hf-gap.md). The default is not changed here (D22).

## 7. Percussion

3rd-harmonic percussion shows only on the opening stab (0.05 to 0.39 s). Later chords are played legato or leave no partial above the floor.

"Old" is the 0.7 drawbar dip for Soft; "new" is the default since PR 1598 (bit-identical to `--b3-percussion-soft-dry on` before it). Renders: C2, rotor stopped, click off, 8 start offsets 0.16 s apart, median.

| Percussion line over the mean drawbar line, dB | Recording | Old, scanner | New, scanner | Old, processor | New, processor |
|---|---:|---:|---:|---:|---:|
| A4, 0.06 to 0.12 s | +2.1 | +0.9 | -2.2 | +1.9 | -1.2 |
| B4, 0.14 to 0.20 s | -4.4 | -9.4 | -12.6 | -8.8 | -11.9 |
| B4, 0.23 to 0.29 s | -14.5 | -21.2 | -24.3 | -20.8 | -23.8 |
| A4 percussion over the E5 4' line, both 1319 Hz | 8.1 | 16.5 | 13.3 | 18.4 | 15.2 |

- **Level: cannot tell.** Against the drawbar mean the recording is nearer "old"; against the drawbar at the same frequency it is nearer "new". The two references disagree by about 10 dB, three times the 3.1 dB in question. The absolute drawbar level, which the change moves, is not in an MP3.
- **Decay:** B4 falls 10.1 dB between the two windows in the recording and 11.7 to 12.0 dB in the renders. That agrees within what 60 ms windows can resolve.
- **Firmware:** for this preset the ARM ends with `DM 0xB44C0 = 1.0` and `0xB44EB = 1` (`--dump-msgs`, VERIFIED run), as in [organ-percussion-soft-dry](organ-percussion-soft-dry.md) section 1.

## 8. LLE

`lle_engine_run` could not be used as a reference here. With the preset stored in the EEPROM image (`arm_program_load.build_image`), the program title is recalled (checked with `arm_program_load.py`), but:

| Test (one F4 key) | Result (VERIFIED, runs) |
|---|---|
| Drawbars `888600030` against `008000000` in the program | identical WAV and identical `pno1` messages; nine footages sound in both |
| The same through `--cc` 16 to 24 | identical WAV |
| `--keep-boot-ports`, `--boot-log` from `arm_bulk_tables.py capture --eeprom`, `--fx-routing firmware` | identical for both registrations |
| Rotary off, no `--fx-routing firmware` or `--fx-to-rotary` | silent |
| Percussion on against off | `pno1` messages differ, WAV identical |
| Vibrato type V1 against C2 | WAV identical; the last `DM 0xB44AE` sent is 0 (vibrato off) |

This disagrees with the drawbar sweep of [core-vs-lle-audio](core-vs-lle-audio.md) (`lle_golden`) and with the percussion run of [organ-percussion-soft-dry](organ-percussion-soft-dry.md). A live physical-drawbar state in the harness is one possible reason (ASSUMED, not traced). The firmware comparison above therefore uses the core's firmware paths: the scanner sections and the B3 processor (`--b3-processor on --b3-scanner on`), which run the DSP code on ARM-derived words.

## 9. Rotary and width

| Source | L/R correlation | Side over mid | L-R level swing, 0.9 to 2.5 kHz |
|---|---:|---:|---|
| Recording | 0.51 | -4.9 dB | no dominant rate; strongest component 1.3 dB |
| Render, rotor slow | 0.84 | -10.7 dB | 7 dB at 1.53 Hz |
| Render, rotor stopped | 0.59 | -5.8 dB | 0.5 dB |
| Render, rotary off | 1.00 | -30 dB | |

## 10. What the MP3 cannot show

- Absolute level, and so any gain that moves all drawbars together.
- The encoder and whatever followed the instrument (interface, EQ, room).
- The rotor state, and whether the rotary or drive was changed from the stored values.
- The OS version of the instrument.
- Key velocity and exact release times.

**Later (2026-12-26):** follow-up 1 is partly answered in [organ-w4-accuracy](organ-w4-accuracy.md) section 5 (the LLE does follow the stored drawbars of other programs), and whether the firmware scanner becomes the default is an owner question (D1676).

## Implications

- The native key click and the default native scanner are both audible gaps against hardware here. Both already have opt-in alternatives (`--organ-key-click off`, `--b3-scanner-only on`).
- Nothing here argues for or against PR 1598.
- A decoded preset type of V1 is not proof of what an older preset sounded like.

## Follow-ups

1. Find why `lle_engine_run` ignores the B3 registration; until then do not use it to judge drawbar balance, percussion level or vibrato.
2. Trace how OS v1.66 loads a `0x00C9` organ preset (vibrato type).
3. A hardware clip of percussion on and off, same notes and level setting, would decide section 7.
