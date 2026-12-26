# A square pluck on hardware, in the LLE and natively: envelope rates and Filter Drive

- **Checked:** 2026-12-23, OS v1.66.
- **Sources (local, never committed):** a forum recording of a Stage 4 playing the program `Solid ground` (mp3) and that `.ns4p`, both supplied by the owner; `lle_engine_run` (firmware routing, effects off, velocity 100); `ns4 render-patch`. Derived numbers only; no audio or program is tracked.
- **Question:** the recording's square pluck decays slower than ours and has a 2nd harmonic we lack. Does the firmware explain it, and where does the native port differ?

The program has one synth layer: PURE Square, Unison 1, LP24 at knob 59, resonance 0.06, Filter Drive 1, filter envelope amount 0.65, amp decay knob for 915 ms. Harmonic levels are Hann-window peaks (40 ms) from the note start. Velocity of the recording is unknown.

## 1. Recording against LLE against native (EMPIRICAL)

Fundamental in dB relative to 20 ms; 2nd harmonic in dB relative to the fundamental at the same time.

| Note (key) | Source | h1 at 50 / 100 / 200 / 300 / 450 ms | h2 - h1 at 20 / 50 / 100 ms |
|---|---|---|---|
| 219.5 Hz (56) | recording | -1.4 / -2.3 / -6.7 / -9.5 / -15.0 | -23 / -24 / -25 |
| | LLE | -0.8 / -3.7 / -9.3 / -15.7 / -21.6 | -32 / -27 / -27 |
| | native default | -3.8 / -9.2 / -16.8 / -17.6 / -23.4 | -68 / -66 / -65 |
| | native `--synth-settled-rates` | -2.8 / -8.1 / -16.2 / -17.5 / -24.9 | -68 / -66 / -66 |
| 367.7 Hz (65) | recording | -2.4 / -3.9 / -10.1 / -12.4 / -19.9 | -26 / -31 / -49 |
| | LLE | -1.3 / -5.7 / -11.4 / -17.0 / -28.1 | -30 / -26 / -29 |
| | native default | -6.1 / -14.6 / -18.0 / -23.4 / -29.5 | -79 / -79 / -79 |

The LLE is much nearer the recording than the native engine on both points. The recording still decays a little slower than the LLE.

## 2. The two causes, one field changed at a time (Unison off)

Unison is off here because the two detuned voices beat and change the levels over time.

**Amp envelope (filter off).**

| h1 at | 50 ms | 100 ms | 200 ms | 300 ms | 450 ms |
|---|---:|---:|---:|---:|---:|
| LLE | -0.5 | -2.2 | -6.8 | -10.7 | -17.8 |
| native default | -1.4 | -4.1 | -10.5 | -14.1 | -21.0 |
| native `--synth-settled-rates` | -1.0 | -3.2 | -8.3 | -11.5 | -17.5 |

The settled rate tables (D237, VERIFIED) follow the LLE within 1.5 dB; the default tables decay too fast. A clean PURE Square patch with the filter off gives the same (decay knob 41, 100 / 200 / 300 ms: LLE -12.3 / -27.2 / -42.3, default -17.5 / -37.0 / -56.4, settled -13.6 / -28.7 / -43.7). The default flip of the tables is part of PR 1314.

**Filter Drive.** `h2 - h1` at 20 / 50 / 100 ms:

| LLE | value |
|---|---|
| Drive 1 (the program) | -35 / -29 / -29 |
| Drive 0 | -67 / -67 / -66 |
| filter off | -66 / -66 / -66 |

The 2nd harmonic is made by the Drive stage behind the filter. The first native port used the Ladder24 words and table on every filter type, and made no 2nd harmonic here (-53 to -68 dB). LP and the other non-ladder types have their own words and a strongly asymmetric table ([synth-filter-drive](synth-filter-drive.md)). With those (opt-in `--synth-filter-drive`), key 56, `h2 - h1` at 20 / 50 / 100 ms:

| Source | h2 - h1 | DC over the first 200 ms |
|---|---|---|
| LLE | -35 / -29 / -29 | -0.0008 |
| native with the switch | -34 / -36 / -39 | -0.0004 |

It matches at the attack. It falls faster after 50 ms, together with the filter envelope below.

## 3. Not settled

- **Filter envelope.** With Drive off, the LLE 3rd harmonic falls -12 / -16 / -24 / -30 dB at 20 / 50 / 100 / 200 ms, native with settled rates -14 / -21 / -29 / -29: the native filter closes earlier. The velocity of the recording changes this depth.
- The arpeggiated SUB step (`Hungry like the wolf`) and the brightness of the sample pad (`Too young`) from the same forum are measured in [forum-recordings-hardware-vs-models](forum-recordings-hardware-vs-models.md).

## Implications

- The LLE is a usable target for this sound; the envelope and drive work does not need the keyboard.
- Next: the filter envelope under the firmware rate laws.
