# Organ against a Stage 4 in a public "Organ 3" comparison video

- **Checked:** 2026-12-26
- **Sources (local, never committed):** a public video that plays the two instruments side by side (YouTube `ojUiNlWII-M`, 22 min 55 s, file dated 2025-12-10, 4K with Opus 48 kHz stereo); OS v1.66 update file and factory bank v1.66; program `B3 Jazz Split` (Bank A), the program named on the Stage 4 display; `ns4 render-patch`; `lle_engine_run --keep-boot-ports` (real ARM and SHARC images, FX images left out so the organ lane reaches the host). A local speech-to-text model gave the segment times. Only derived numbers are recorded here.
- **Question:** where the video plays the Stage 4 organ, do the native core and the firmware paths agree with it?

## 1. What the video can and cannot show

| Item | Finding | Tag |
|---|---|---|
| Which instrument sounds | Stage 4 is the top keyboard; the Organ 3 has the two lower manuals. Segments were assigned from the hand position | VERIFIED (frames) |
| Models played | B3 only. **No Farfisa and no Vox**, so nothing here tests them, including the v1.52 Vox treble and key onset change | VERIFIED (panel and speech) |
| OS version | The video is dated after OS v1.52 (2025-08-21). The installed version is never shown | n/a |
| Readable on the panel | drawbar LED ladders, model, vibrato / chorus on and C3, Soft percussion LED in the close-ups from 1000 s | VERIFIED (frames) |
| Not readable | percussion LEDs in the wide shot (140 to 180 s), Sound menu settings (Tonewheel Mode is said to be Vintage 2, Click Level is not said) | n/a |
| Recording chain | Focusrite 8i6 into Pro Tools, no added effects (said), each instrument's level matched to the voice in editing. **Absolute levels and Stage against Organ 3 balance mean nothing** | stated in the video |
| Effects | "a little bit of stage reverb" | stated in the video |

## 2. Summary

| Area | Recording against firmware / core | Verdict |
|---|---|---|
| Rotor fast speeds | horn 6.90 Hz, drum 6.30 Hz; spec 6.8892 / 6.2987 Hz | **agrees** |
| Percussion decay (slow) | follows the firmware law; LLE and core within about 2 dB | **agrees** |
| Percussion recharge | a note after a short release is quieter and shorter | agrees (one note) |
| Drawbar dip with percussion on | -3.0 dB; firmware Normal is -3.1 dB, Soft is 0 dB | agrees if the volume was Normal (section 4) |
| Key click | LLE within 2 to 4 dB at 1.5 to 6 kHz; **native default 25 to 27 dB too loud** | **native disagrees** |
| Drawbar balance at D5 | LLE and core agree with each other within 1.5 dB; both differ from the recording by up to 13 dB | cause is after the organ chip |
| Which drawbar makes which partial | exactly one new partial per drawbar, all nine | agrees |

## 3. Drawbar test (206 to 282 s)

Drawbars added one at a time from 16', all at 8, percussion and vibrato off, rotary slow, drive 0. Each state ends on one held key (D5 sounding pitch at 8', 587.33 Hz), 0.6 to 1.7 s. Levels are the power in +-1.2 % of each partial, L and R averaged. Per state: [organ-nord-organ3-clip-drawbars.csv](data/organ-nord-organ3-clip-drawbars.csv). Drawbars that are off sit 31 to 85 dB below the 16' line.

Mean over the states that have the drawbar, dB re the 16' partial:

| Render | 16' | 5 1/3' | 8' | 4' | 2 2/3' | 2' | 1 3/5' | 1 1/3' | 1' |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Recording | 0 | +5.2 | -8.9 | +4.6 | -5.5 | -9.4 | -13.8 | -10.4 | -11.1 |
| LLE organ lane (no FX, no rotary), all nine out | 0 | -4.4 | -3.0 | -7.3 | -8.9 | -10.5 | -18.3 | -13.2 | -14.9 |
| Core, rotary off, all nine out | 0 | -5.4 | -4.1 | -8.4 | -9.7 | -11.2 | -18.9 | -14.1 | -16.4 |
| Core default (engine rotary, slow) | 0 | -4.3 | -3.7 | -9.0 | -11.0 | -11.9 | -20.1 | -15.3 | -17.8 |
| Core `--b3-tail off` | 0 | +2.8 | +0.3 | +0.3 | +0.7 | +1.5 | -5.4 | +0.3 | -0.8 |
| Core `--leslie firmware` | 0 | +0.5 | +0.6 | -1.8 | +2.7 | +3.1 | -5.4 | -6.0 | -14.6 |
| Core `--leslie firmware --leslie-ring frozen` | 0 | -3.2 | -1.4 | -8.4 | -8.3 | -9.7 | -17.2 | -12.4 | -16.2 |

- Caveat: [PR 1613](https://github.com/ymatrix1/nd-matrix-1/pull/1613) found runs where `lle_engine_run` gave the same audio for different drawbar registrations and for percussion on and off. Until that is explained, the LLE rows here (balance, percussion level and dip) are weak evidence. The all nine out case is what those runs played whatever the registration.
- The core's dry balance is the LLE's. The difference to the recording therefore arises after the organ chip (rotary speaker and cabinet, plus the room reverb), which neither render models faithfully ([b3-leslie-native-vs-lle](b3-leslie-native-vs-lle.md), OQ42). The LLE run here had no Leslie loaded.
- The shape (8' low, 5 1/3' and 4' high) is what a two-rotor cabinet with a crossover near 800 Hz can do. That is a reading, not a measurement.
- Unknown: the horn / rotor balance. It is read out at 440 s ("50-50" and "60-40" on the two instruments), after this test, and which value was active here is not clear.
- **No constant is changed.**
- Between states 3 and 4 the 16' partial drops 4.5 dB and stays there to state 9. Our renders do not (0.0 dB). Instrument, rotor or editing gain cannot be told apart.

## 4. Percussion (146 to 175 s, rotor stopped)

888 drawbars, percussion third harmonic. The stored setting of the program is Soft, Slow, Third, and the speech says "soft decay and the harmonic third".

### 4.1 Decay

Level of the percussion partial re its onset, dB:

| Time after onset (s) | 0.1 | 0.2 | 0.3 | 0.4 | 0.5 | 0.6 | 0.7 | 0.8 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Recording (mean of 4 partials, 2 onsets) | -1.6 | -3.9 | -6.4 | -10.6 | -16.1 | -22.5 | -32.5 | -43.9 |
| LLE (1,175 Hz) | -1.9 | -4.8 | -8.3 | -12.3 | -17.3 | -23.9 | -34.5 | -44.5 |
| Core default, rotary off | -1.9 | -5.1 | -8.4 | -12.6 | -17.5 | -24.4 | -33.8 | -43.7 |

- The hardware curve bends down on a dB scale and reaches silence. The firmware law `e = a e + b`, gain `max(e, 0)^2`, slow words ([organ-percussion-consumer](organ-percussion-consumer.md)) with only a free level fits the four partials with 0.8 to 1.6 dB rms. A straight exponential fits worse (1.5 to 2.1 dB). EMPIRICAL (recording), and the first hardware support for D465 found in this repository's notes.
- A fifth onset (154.6 s) follows a release of about 30 ms. It is 5 dB quieter and dies after about 0.6 s instead of 0.85 s, as the firmware's recharge predicts for a gap that short.

### 4.2 Drawbar dip and volume setting

Same chords before and after percussion was switched on (lower partials, 80 to 680 Hz):

| Chord | Frame pairs | Change (dB) |
|---|---:|---:|
| 110, 165, 220, 262, 330 Hz | 66 | -3.0 |
| 165, 196, 262, 330, 392 Hz | 42 | -3.1 |
| 147, 196, 247, 294, 392 Hz | 8 | -2.4 |

The firmware multiplies the output by 0.7 (-3.1 dB) for Normal. For Soft the ARM leaves 1.0 ([organ-percussion-soft-dry](organ-percussion-soft-dry.md)), and the LLE chord here shows 0.0 dB. **Which volume was set cannot be read.** The percussion partial starts about 15 dB above the drawbar partial at the same frequency (784 Hz). Same frequency means the cabinet cancels. LLE Soft puts percussion about level with a drawbar line and Normal about 10 dB above it, so the recording leans to Normal. It rests on one partial and on which keys hold the 784 Hz wheel. **This video does not settle Soft**, and it is no evidence for or against D1314a's Soft dip.

## 5. Key click

Peak 5 ms level at a key-down, dB re the held level of the whole signal. 888 drawbars, percussion off.

| Source | 1.5 to 3 kHz | 3 to 6 kHz | 6 to 12 kHz |
|---|---:|---:|---:|
| Recording (median of 4 onsets, rotor stopped) | -28.7 | -38.5 | -56.9 |
| LLE organ lane | -31.0 | -35.2 | -38.6 |
| Core default | -4.1 | -11.3 | -19.5 |
| Core `--organ-key-click off` | -54.3 | -66.3 | -79.9 |
| Core `--b3-processor on`, before this finding (burst added) | -3.1 | -10.3 | -18.5 |
| Core `--b3-processor on`, burst off | -40.0 | -39.5 | -45.7 |

- The native noise burst is 25 to 27 dB above the recording at 1.5 to 6 kHz. The firmware has no noise source ([organ-bleed-click](organ-bleed-click.md) s4) and its own transient, on the LLE, lands near the recording. Above 6 kHz the LLE is high, as expected without a cabinet.
- Passing our renders through Opus at 128 kb/s moves these figures by 0.2 dB or less, so the codec does not explain the gap.
- Switching the burst off on the default path leaves it about 25 dB too soft: the default weight path does not make the firmware's transient. **The default is therefore not changed.** The processor stage does make one, so only there is the burst wrong by construction (#1619).
- Limits: the chords differ (about the same register), the recording has reverb and a cabinet, the LLE has neither. Click Level is unknown (High only lowers it, 0 to -5.8 dB).

## 6. Rotary speaker and chorus

| Item | Recording | Firmware / spec | Tag |
|---|---|---|---|
| Horn fast | 6.90 Hz (sidebands at 784 and 1,047 Hz) | 6.8892 Hz | EMPIRICAL, +-0.05 |
| Drum fast | 6.30 Hz (sidebands at 196 to 392 Hz) | 6.2987 Hz | EMPIRICAL, +-0.05 |
| Drum speed up | 0.84 and 0.92 Hz/s (two ramps, 928 and 979 s) | 0.98 Hz/s | EMPIRICAL, short windows, consistent within the estimator |
| Horn speed up and brake | about 1 s or less | 6 Hz/s | qualitative |
| Slow speeds | not measured | 0.787 / 0.718 Hz | n/a |
| C3 chorus rate and depth | not separable from the horn at 6.9 Hz | scanner `ASSUMED` | **cannot be told** |

## Implications

- The firmware rotor words with the `F / 44,100` ratio and the slow percussion envelope match this instrument.
- The B3 drawbar balance gap is a rotary and cabinet question, not a drawbar law or wheel level question.
- The native key click is far too loud. Removing it alone would not match either.

## Follow-ups

1. Default path key transient: find why the weight path's step is about 25 dB weaker than the LLE's, then retire the burst (owner: default change, D22).
2. Drawbar balance: repeat section 3 on the LLE with the Leslie loaded once that chain is trusted (OQ42).
3. A rotor-stopped recording with a close-up of the percussion LEDs and Soft against Normal would settle section 4.2.
4. A C1 to C3 held note with the rotary stopped is still needed for the scanner.
