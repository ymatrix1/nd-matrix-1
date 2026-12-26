# EP Classics demos against the core and the LLE

- **Checked:** 2026-12-26. Renders built from `main` at `ce0838d0`, OS v1.66.
- **Sources (downloaded to a directory outside the repository, never committed):**
  - Nine demo WAVs linked from `https://www.nordkeyboards.com/sounds/sound-collections/ep-classics/` (48 kHz, 16 bit, stereo, Logic Pro exports dated 2026-06-11).
  - `EP Classics Bundle.ns4pbundle`, the Nord Stage 4 download of the same page (`/wt/api/main/v1/download/sample_instruments/20/collection/2360/`, 572,021,605 bytes): 64 programs, 13 `.npno`, 1 `.nsmp4`.
  - Download approved by the repository owner.
- **Question:** what do the demos show about our electric pianos, is each difference a port gap (core against LLE) or something neither model has, and what can a demo not tell?
- **Data:** [data/ep-classics-demos.csv](data/ep-classics-demos.csv) (derived numbers only).

Every number is **EMPIRICAL**: nine demos, notes estimated from audio. No constant was changed or fitted.

## 1. Result

| Rank | Difference | Programs | Core against LLE | Against the recording | Confidence |
|---:|---|---|---|---|---|
| 1 | **The key-up sample is very loud.** The default render jumps 13 to 32 dB when keys or the pedal release. The recordings do not jump (-1.2 to +1.5 dB) | all 9 | agree (LLE 23 to 34 dB): **not a port gap** | `--legacy-piano-keyup` cuts the jump to -9 to +7 dB (79: 17 dB) | **High** |
| 2 | **72 C Silence is 14 to 20 dB brighter at 3 to 9 kHz** at every replay velocity (19 dB at the matched one, 7 dB at 1.5 to 3 kHz) | 72 | dry voice agrees within 2.4 dB of colour | cause not found | Medium |
| 3 | **Reverb programs are narrower** (side over mid 6 to 7 dB lower) | 68, 70, 72 | not testable (section 6) | | Low |
| 4 | 79 GD Love release tail stays high even with the old key-up (-11 against -27 dB at 400 ms) | 79 | not run | `--legacy-all` matches; the switch was not isolated | Low |

Not differences:

| Item | Finding |
|---|---|
| Missing brightness on the four short funk demos (up to 39 dB) | A **velocity estimate** fault. It closes when all four programs, which share one performance, are played 60 to 75 steps harder (section 4) |
| Velocity to brightness law | Core follows the LLE within 2.5 dB of colour at velocity 54, 90 and 127 (59, 80) |
| Piano unison 3 width (76) | Side over mid -10.2 dB against -10.1 dB at the matched velocity, equal in each of three bands |
| Held decay under the pedal | Within 1.6 dB/s on the five pedalled demos |
| Modulation rate where it can be read | A-Pan 74: 3.62 Hz against 3.63 Hz. Modulation on 80: 1.51 against 1.57 Hz |

## 2. Libraries and settings

**No library is missing.** The bundle holds every sound the nine programs name.

All nine are piano only: no organ, no synth, no split, no transpose, master compressor and global effects off. Pedal Noise on, String Res off, Soft Release off, Dyn Comp off on the sounding layers (68 layer B: Pedal Noise off).

| Program | Library | Size | Level | Timbre / touch / unison |
|---|---|---:|---:|---|
| 59 RaySay | Wurlitzer 1 6.3 | 8.7 MB | 0.84 | Bright / Medium / 0 |
| 68 NY Splash, layer A | EP6 Sparkletop XL 6.1 | 20.4 MB | 0.88 | Soft / Heavy / 0 |
| 68 NY Splash, layer B | Wurlitzer 2 6.1 | 24.1 MB | 1.00 | Soft / Heavy / 0 |
| 70 DoctorZ | EP9 Stockholm XL 6.0 | 105.8 MB | 0.89 | Soft / Heavy / 0 |
| 72 C Silence | EP8 Nefertiti XL 6.2 | 30.3 MB | 0.84 | Mid / Heavy / 0 |
| 74 FloresCanto | EP9 Stockholm XL 6.0 | 105.8 MB | 0.89 | Bright / Heavy / 0 |
| 76 LetTheChild | EP9 Stockholm XL 6.0 | 105.8 MB | 0.65 | Dyno1 / Heavy / 3 |
| 79 GD Love | EP3 Shallow Close Lrg 6.1 | 11.1 MB | 1.00 | Dyno2 / Heavy / 0 |
| 80 HotterThanDo | EP2 Ideal Timbre Lrg 6.1 | 10.9 MB | 0.68 | Dyno2 / Heavy / 0 |
| 82 LadyThrill | EP5 BrightTines XL 6.1 | 24.6 MB | 1.00 | Dyno2 / Heavy / 1 |

Effects (knobs 0 to 1, EQ in dB, mid index 0 to 127, drive 0 to 10):

| Program | EQ bass / mid (index) / treble; amp | Comp (slow) | Mod 1 (rate, amount) | Mod 2 (rate, amount) | Delay (rate, mix, feedback) | Reverb (amount) |
|---|---|---|---|---|---|---|
| 59 | +2.25 / -3.75 (42) / -2; drive 0.2 | off | off | off | off | Room, Bright (0.17) |
| 68 A | 0 / -11.25 (8) / 0 | off | off | off | off | Room (0.23) |
| 68 B | 0 / -15 (25) / -9.25; LP24 | off | off | off | off | Room, Bright (0) |
| 70 | -15 / 0 / 0; Twin II, drive 1.1 | off | off | off | 0.52, 0.16, 0.30, ping-pong, filter | Room Predelay, Bright (0.24) |
| 72 | -10.75 / 0 / -15 | 0.61 | off | Vibe mono (0.32, 0.31) | off | Hall, Bright (0.35) |
| 74 | -15 / +8.75 (20) / +11.25 | off | A-Pan (0.34, 0.68) | off | 0.77, 0.14, 0.10 | Hall Chorale (0.39) |
| 76 | +15 / +7.75 (75) / -6.25 | 0.38 | off | Phaser I (0.31, 0.24) | off | off |
| 79 | 0 / 0 / +3.75 | off | A-Pan (0.17, 0.19) | Chorus (0.27, 0.73) | off | Stage (0.29) |
| 80 | 0 / +13.75 (80) / 0 | 0.61 | A-Pan (0.14, 0.45) | Chorus var. (0.16, 0.63) | off | off |
| 82 | 0 / 0 / 0 | off | off | Chorus var. (0.17, 1.00) | off | Hall (0.35) |

## 3. Method

1. **Two performances.** Onset envelopes align at 0 ms lag within each group, so the demos are two MIDI takes: A = 59, 68, 76, 80 (13.7 s, short funk notes, no pedal); B = 70, 72, 74, 79, 82 (16.4 to 17.7 s, sustain pedal).
2. **Notes and pedal.** Transkun 2.0.1 on each WAV (torch 2.6.0 CPU; 2.16 cannot load it), then `tools/midi_events.py`, as in [piano-transcription](piano-transcription.md). Per performance, a note is kept if two demos agree on pitch within 60 ms (B also keeps 79's own notes that are not an octave or twelfth harmonic of a shared one). Velocity is the median. A: 53 notes; B: 43 notes. Note ends were then set from the audio: final release at 12.75 s (A) and 15.12 s (B). B's pedal is 74's transcription. Note lists are not committed.
3. **Core.** `ns4 render-patch "Program/Bank G/<name>.ns4p" --backup <bundle> --events <take>.json`, with the OS v1.66 update set as the firmware file. Effect ablations use `nord_tools::full_census::only_effects_bytes`.
4. **LLE.** `lle_census_native` index, then `tools/lle_full_census.run_oracle` with the pedal folded into note lengths and events 1 ms apart, `--smp-bus-tap`, and the program's reverb.
5. **ARM.** `tools/arm_piano_keyup_select.py` and `tools/arm_piano_keyup.py` on the bundle's libraries.
6. **Measures.** Colour: third octave band levels from 40 Hz, render minus recording, gain removed, mean absolute value over bands within 55 dB of the peak. Band gaps: share of total power, render minus recording. Release burst: loudest 20 ms from 20 ms before to 350 ms after the release, minus the RMS from 550 to 50 ms before it. Side over mid and held decay: RMS ratio and fitted slope.

The demo files peak between -2.1 and -1.0 dBFS, so each was normalised. **Absolute level is not compared.**

## 4. Velocity

| | Performance A | Performance B |
|---|---|---|
| Transcribed velocity, p10 / median / p90 | 48 / 54 / 65 | 38 / 49 / 69 |
| Offset with the lowest mean colour gap | +75 (+60: 3.8 dB, +75: 3.1 dB) | +45, flat (5.4 dB at 0, 4.5 dB at +45) |
| Offset used for the matched figures | +60 | +45 |

Colour gap of the default render in dB:

| Offset | 59 | 68 | 76 | 80 |
|---:|---:|---:|---:|---:|
| 0 | 16.3 | 8.8 | 15.1 | 7.7 |
| +30 | 7.4 | 5.6 | 11.2 | 6.3 |
| +60 | 2.9 | 2.9 | 5.1 | 4.1 |
| +75 | 2.7 | 3.1 | 3.2 | 3.5 |

- A 53 note funk take at median 54 is not credible for this brightness. Transkun is trained on acoustic pianos.
- The offset is **not** a measurement. It fits the input to our own velocity law, so it cannot test that law against hardware. Core and LLE share that law.
- At offset 0 the LLE dry voice also misses the recordings (-31 and -32 dB at 1.5 to 3 and 3 to 9 kHz on 59).

## 5. Release and pedal

Burst in dB over the level before the final release:

| Program | Recording | Default | `--legacy-piano-keyup` | `--legacy-all` | LLE dry |
|---|---:|---:|---:|---:|---:|
| 59 | -0.3 | 18.6 | -4.6 | -3.4 | 23.6 |
| 68 | -0.6 | 24.3 | -3.7 | -0.4 | 30.0 |
| 70 | -0.1 | 24.6 | 4.4 | 0.2 | 31.8 |
| 72 | -1.2 | 24.8 | 5.4 | 0.7 | 30.5 |
| 74 | -0.4 | 27.4 | 6.0 | 1.8 | 27.7 |
| 76 | 1.5 | 12.9 | -8.9 | 1.0 | 23.0 |
| 79 | -1.2 | 31.6 | 17.1 | 1.7 | 32.4 |
| 80 | 0.2 | 15.2 | -5.3 | -3.2 | 27.4 |
| 82 | 0.0 | 23.9 | 7.3 | -0.0 | 33.8 |

One held note 55, dry, key-up peak **over the note's own strike peak**:

| | Velocity 54 | Velocity 100 |
|---|---|---|
| Default | +11.7 to +18.9 dB | +7.8 to +13.7 dB |
| `--legacy-piano-keyup` | -15.9 to -2.1 dB | -7.2 to -1.6 dB |

- **Not attributable to the pedal or to chords alone:** a single note shows it, and 59 (no pedal) shows it.
- **Cause in firmware, as far as it was followed:**
  - The ARM does write a high key-up level `F15` for these libraries: 1.0 for Wurlitzer 1 at velocity 54, 100 and 127, and 0.81 to 1.0 for EP9, against note voice levels of 0.28 to 0.38 (**VERIFIED**, ARM run, key 55 and 64).
  - On EP9 the key-up voice record names the same output (`0x9404E`) and the same pan words (`0x70000000` twice) as the note voices. No word found lowers it.
  - The LLE runs the real SMP code on those words and bursts too. The post stage route (`--smp-gates`, IIR accelerator on) gives the same key-up figures as the tap on 59, 72, 76 and 80.
  - So whatever quietens the instrument is outside what we model. **Open.** Candidates: the post stage with the gate words the instrument really holds (OQ50, bean `ns4-d83b`, the stand-in forces 1.0), or a gain between the sample DSP and the output.
- [D1594](../decisions/D1594-piano-key-up-and-dyn-comp-law-are-default.md) made this level the default on an LLE comparison, with no recording. These nine recordings contradict it for electric pianos. Grands and uprights were not tested here.
- **Pedal noise cannot be isolated:** every pedal move in B falls on a note, and A has no pedal.
- With the old key-up, tails at 100 to 700 ms are within 1 to 7 dB on 70, 72, 74 and 82 (82 within 1 dB). 79 is the exception (rank 4).

## 6. Effects

Colour gap in dB with the effect on and off, at the matched velocity with the old key-up:

| Program | All on | Mod 1 off | Mod 2 off | Amp/EQ off | Comp off | Delay off | Reverb off |
|---|---:|---:|---:|---:|---:|---:|---:|
| 59 | 3.2 | | | 4.0 | | | 3.2 |
| 68 | 3.7 | | | 5.3 | | | 3.8 |
| 70 | 4.4 | | | 4.5 | | 4.4 | 4.5 |
| 72 | 6.3 | | 6.4 | 6.0 | 6.4 | | 6.3 |
| 74 | 4.1 | 4.1 | | 3.8 | | 4.0 | 4.2 |
| 76 | 3.9 | | 4.5 | 4.3 | 3.9 | | |
| 79 | 3.0 | 3.0 | 3.4 | 2.5 | | | 3.0 |
| 80 | 4.3 | 4.3 | 4.5 | 4.7 | 4.4 | | |
| 82 | 4.4 | | 4.6 | 4.4 | | | 4.4 |

| Effect | What the demos can say |
|---|---|
| Amp / EQ | The only block that moves colour by more than 0.6 dB. 72: the core's cut reaches -9 to -14 dB at 2.5 to 6.5 kHz, and the recording is still 19 dB darker |
| Mod 1, Mod 2 | Rates agree on 74 and 80. Depth on 74: 19.6 dB recording, 16.1 dB core. 79 and 82 rates could not be read reliably from a 3 s chord |
| Compressor | Crest factor differs from -3.6 to +0.7 dB on 72, 76, 80, with unknown export processing: nothing to conclude |
| Delay | Not separable from the notes and reverb on 70 and 74 |
| Reverb | It supplies the width of 59, 68, 70, 72. The core is 6 to 7 dB narrower than the recording on 68, 70, 72, matches 74 and 79, and the LLE is narrower still (by 2 to 9 dB) |

**Timbre switch.** `--firmware-piano-timbre` moves colour both ways and the sign depends on velocity (76 and 80 better at offset 0, 79 worse at both). No verdict.

**LLE limits found here.**

- The piano tap route runs no program mod, amp, EQ, compressor or delay.
- `--smp-bus-tap` reads the pair **before** the sample DSP's piano filters, even with `NS4_LLE_IIR_ACCEL=1`, and the post stage route gave the same output. The LLE cannot judge timbre.
- 68's two layers render wrongly on the tap route (27.8 dB of colour from the core). Its LLE colour is not used.

Dry voice, core against LLE, colour in dB: 59 1.7, 70 2.1, 72 2.4, 74 4.2, 76 0.9, 79 2.8, 80 1.6, 82 3.2.

## 7. What a demo cannot tell

- Velocity, so neither level nor the velocity to timbre law against hardware.
- Absolute level (normalised files).
- The exact notes, note ends and pedal positions.
- Which instrument model and OS version played it, and what the export processed.
- Pedal noise, delay, compressor amount, or any single effect.

## Implications

Fixes worth doing, in order:

1. **Return the firmware key-up level to opt-in (`--piano-keyup-fw`) for electric pianos**, keeping the Dyn Comp law of D1594. This picks an existing behaviour, not a new constant. It needs the owner's decision.
2. **Find what attenuates the key-up on the instrument** before the level is made default again (section 5). Then check grands.
3. **72 C Silence:** read what the ARM writes on recall (amp type, tone stack, Vibe) and compare with the decode. EQ alone does not explain 19 dB.
4. **LLE tooling:** let the tap read the filtered pair when the accelerator runs, and fix the second piano layer.
5. **Ask for one recording:** a dry EP (EP9 or Wurlitzer 1), single notes at known MIDI velocities (40, 80, 127), with a key release, a pedal lift and the pedal pressed and lifted alone. It settles items 1, 2 and the velocity law.

## Follow-ups

- Isolate which `--legacy-all` switch fixes the 79 tail.
- Check the reverb stereo width on 68, 70, 72 with an LLE route that runs the whole reverb chain.
- No decision or spec changed in this note.
