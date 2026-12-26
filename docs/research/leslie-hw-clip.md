# The internal rotary of a real Stage 4, against our firmware and native paths

- **Checked:** 2026-12-26.
- **Sources (local, never committed):** one public recording comparing the internal rotary with a Neo Ventilator (youtube `ox_S2vsMY3c`, dated 2024-05-26, opus audio, stated as line out into a DAW, tracks normalised); OS v1.66 update file and factory bank; `--leslie firmware` with `NS4_LESLIE_TAIL`; the full LLE (`lle_engine_run`, ARM0 and DSP images, `NS4_LLE_FIR_ACCEL=1`, firmware routing, a factory organ program edited to the registration). Numbers only. No audio, frames or firmware bytes are tracked.
- **Question:** what can the recording show about the rotary (speeds, ramps, AM, FM, balance, drive), and do the firmware and our ports agree with it?

Earlier work: [fx-leslie](fx-leslie.md), [leslie-settings](leslie-settings.md), [leslie-cab-tables](leslie-cab-tables.md), [lle-leslie-amp-compare](lle-leslie-amp-compare.md), [leslie-default-flip-evidence](leslie-default-flip-evidence.md).

## Short answer

| Item | Result | Tag |
|---|---|---|
| Slow and fast speeds | equal to the firmware words within 0.3 percent | VERIFIED words, EMPIRICAL clip |
| Ramps | 5 to 17 percent longer on the clip than the 240 tick law reads with the same estimator; the LLE runs the update every 252 ticks in this organ state, not 240 (PR 1616; the period depends on how many timer entries the firmware holds) | VERIFIED (LLE), EMPIRICAL |
| Full LLE against the clip (888, normal mic) | third octave error 0.08 dB, correlation 0.19 against 0.19, level above over below 800 Hz 4.20 against 4.14 dB | EMPIRICAL (one chapter) |
| `--leslie firmware` | close in balance and width, 2.4 dB third octave error, some partials off | EMPIRICAL |
| Default engine rotary | 12.6 dB short of treble, far too narrow, third octave error 6.1 dB | EMPIRICAL |
| Close Mic | ignored by `--leslie firmware`; the ARM words were found (PR 1615) | VERIFIED |

## 1. Material

Chapters 27 s apart hold one chord with timed speed switches. The captions on screen state the registration (888000000 or 888888888), Close or normal mic, C3, EQ and Drive. The notes were read from the spectrum: **C2 C3 G5 A#5 C6 E6** (ASSUMED, all strong partials accounted for).

| Use | Chapter start, s |
|---|---|
| Steady speeds, ramps, depth | 22, 49, 103, 238, 265, 319, 454, 616 (no C3) |
| Stop | 832, 859, 913 (C3 on) |

Ventilator chapters were left out. **Cannot be told:** Mic Angle, the EQ settings behind "EQ on", Rotor and Horn Speed and Acceleration menu choices (the fit says Normal), the OS version (older than the v1.66 used here), absolute level, what the codec did above about 5 kHz, any processing not stated.

Method: each partial is shifted to 0 Hz and low passed; its level gives AM, its phase rate gives FM. Speeds and ramps are fitted with a rate law (linear ramps, harmonics of the rotor phase fitted by least squares). The estimator was run on our own renders, whose ramps are known. The scripts were one-off and are not tracked.

## 2. Speeds

| Rotor, Hz | Clip (range over chapters) | Firmware words at 43,402.34 frames per second |
|---|---|---|
| Horn slow | 0.786 to 0.790 | 0.7873 |
| Horn fast | 6.887 to 6.890 | 6.8892 |
| Drum slow | 0.717 to 0.722 | 0.7185 |
| Drum fast | 6.275 to 6.295 | 6.2987 |

## 3. Ramps, seconds

| Ramp | Clip | Our 240 tick render, same estimator | LLE, from the speed words |
|---|---|---|---|
| Horn slow to fast | 1.06 | 1.00 | 1.09 |
| Horn fast to slow | 0.88 (spread 0.5 to 1.05) | 0.83 | 1.09 |
| Drum slow to fast | 5.93 | 5.65 | 5.95 |
| Drum fast to slow | 2.62 | 2.32 | 2.74 |
| Horn fast to stop | 1.26 | 1.08 | 1.30 |
| Drum fast to stop | 3.06 | 2.84 | 3.31 |

The estimator reads horn ramps and braking short, so compare columns 2 and 3, not column 2 with a law.

## 4. Depth, balance and width

Slow window, 888000000 / 888888888, normal mic. FM is half the 5 to 95 percent swing in cents, in the fast window.

| Measure | Clip | LLE | `--leslie firmware` | Engine rotary |
|---|---|---|---|---|
| Above 800 Hz over below, dB | 4.1 / -0.3 | 4.2 / - | 5.0 / 1.0 | -8.4 / -9.9 |
| Left to right correlation | 0.19 / 0.44 | 0.19 / - | 0.22 / 0.39 | 0.81 / 0.82 |
| 1 to 8 kHz envelope depth, dB | 5.9 / 3.7 | 5.6 / - | 8.3 / 7.5 | 6.9 / 5.0 |
| 40 to 500 Hz envelope depth, dB | 3.2 / 2.7 | 3.9 / - | 4.9 / 4.1 | 5.3 / 5.4 |
| AM, 392 Hz partial, dB | 21.7 / 21.9 | 19.8 / - | 9.3 / 7.8 | 9.3 / 7.7 |
| AM, 932 Hz partial, dB | 20.8 / 22.1 | 20.8 / - | 17.4 / 17.3 | 13.1 / 13.0 |
| AM, 1318 Hz partial, dB | 17.1 / 17.6 | 17.3 / - | 18.2 / 18.2 | 16.7 / 16.7 |
| FM, 932 Hz partial, cents | 41.5 / 40.1 | 40.7 / - | 28.1 / 28.0 | 15.6 / 15.7 |
| FM, 1318 Hz partial, cents | 31.9 / 32.4 | 32.2 / - | 32.1 / 32.1 | 24.6 / 24.7 |

Mean third octave error against the clip over the bands within 35 dB of the total:

| Chapter | Engine rotary | `--leslie firmware` |
|---|---|---|
| 888 normal | 6.1 | 2.4 |
| full normal | 4.7 | 2.5 |
| 888 close | 5.2 | 2.3 (with PR 1615) |
| full close | 4.3 | 2.5 (with PR 1615) |

The firmware port with `--b3-processor on --b3-scanner on` (888 normal) reads 2.8 dB: the slow drum FM and the 196 Hz AM then agree with the clip, the 392 Hz AM does not.

## 5. Drive (colour)

Every drive chapter has EQ on, so drive is read as "Drive 3 with EQ" minus "EQ" (888, Close mic), in dB.

| Band | 1.6 kHz | 2 kHz | 2.5 kHz | 3.15 kHz | 4 kHz | 5 kHz |
|---|---|---|---|---|---|---|
| Clip | -2 | 0 | +10 | +8 | -1 | -5 |
| `--leslie-drive program` minus `boot` | 0 | 0 | +9 | +8 | +8 | +10 |
| Engine rotary, drive 3 minus 0 | 0 | 0 | 0 | 0 | 0 | 0 |

- `--leslie firmware` defaults to `--leslie-drive boot`, so the program's drive does nothing there.
- `program` adds the clip's 2.5 to 3.15 kHz products, and too much above 4 kHz. [leslie-cab-tables](leslie-cab-tables.md) s3 already finds its input level wrong per program. The codec may also remove some of the top, so no number here sizes that error.
- The engine rotary's drive raises the level and adds nothing measurable to the spectrum of this chord.
- With 888888888 the clip changes by 1 to 2 dB only.

## 6. Where they disagree, and why

| Disagreement | Cause | State |
|---|---|---|
| Our ramps shorter than the clip's | the list walker runs the rotor entry every 252 ticks in this state, not 240 | fix proposed, PR 1616 |
| Close Mic does nothing on the firmware path | the port never wrote `DM 0xB2F8A / 0xB2F8B` | fix proposed, PR 1615 |
| Port against LLE and clip (2.4 dB, 392 Hz AM) | open. In the LLE, the only words the ARM sends into the port's memory windows that differ from the port's boot state are the three speed words, so coefficients agree. The right input lane has no effect on the port's output. Left: the history ring surrogate and the FIR0 tail scheduling ([leslie-cab-tables](leslie-cab-tables.md)) | open |
| Braking to Stop | `0xC02090F4` shrinks the step near zero (drum: -0.022 for 285 updates, then -0.008 for 20, -0.004 for 10; horn: -0.06 for 114, then smaller for 10); the port brakes linearly | open, last 0.2 Hz only |
| CC 108 | the ARM reads it as a continuous speed (0 stop, 64 slow, 127 fast; setter `0xC020DA80`, [fx-leslie](fx-leslie.md) s11); the engine maps below 64 to Slow and the rest to Fast | open |
| Engine rotary balance, width, FM | it is our own model, not the firmware's ([lle-leslie-amp-compare](lle-leslie-amp-compare.md)) | no constant was tuned to this clip |

## Implications

- The LLE is a good oracle for the rotary: on the one chapter rendered it matches the hardware within what this recording can resolve.
- The remaining rotary work is making the native port equal the LLE, not fitting to recordings.

## Follow-ups

1. Compare the port's cabinet input and output words with the LLE's on the same input, to find the 2.4 dB.
2. Render the Close, full registration and Drive chapters in the LLE.
3. Port the braking phases of `0xC02090F4`.
4. Decide the CC 108 law.
