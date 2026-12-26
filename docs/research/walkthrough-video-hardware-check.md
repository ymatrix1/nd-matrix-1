# A Stage 4 walkthrough video against the piano, synth and effects paths

- **Checked:** 2026-12-26 (`main` @ `1d625845`, so after pull request 1594)
- **Sources (local, never committed):** a public walkthrough of the Stage 4 (YouTube `-olO1CEEjtY`, 58 min, dated 2023-03-28, a file the owner uploaded: 4K video, 48 kHz Opus stereo); factory backup v1.66; OS v1.66 update file; `ns4 render-patch` (release build); Transkun for notes and pedal; faster-whisper `small.en` and Silero VAD, both run locally, for speech; `tools/arm_piano_keyup.py` (unicorn).
- **Question:** where the instrument plays without talk and its settings are readable, do our PIANO, SYNTH and EFFECTS paths behave like it? Organ and rotary speaker are out of scope.

No audio, video or frames are committed. No source file or default is changed. Every result below is **EMPIRICAL** (one upload, one performer) unless it says otherwise.

## 1. Short answer

| # | Finding | Confidence |
|---|---|---|
| 1 | **The default piano key-up sample (on since pull request 1594) is far louder than on the recording.** With it, the level jumps when a key is let go; on the recording it does not | medium to high |
| 2 | **The Dyn Comp law made default by the same pull request is supported.** The old law gave about 6 dB too much | medium |
| 3 | **Clavinet D6 is stereo in our render and mono on the instrument** (with an amp model on) | high for the difference, cause not found |
| 4 | **Sample synth release is about 1.45 times faster on the instrument** than in our render at the same displayed time | medium |
| 5 | Spring and Stage reverb width and Mod 2 mono or stereo behaviour agree. Piano spectrum is close | medium to low |

## 2. Method and limits

| Step | How |
|---|---|
| Speech-free stretches | Words from the speech recogniser and spans from the voice detector are removed. 139 stretches of 1.8 s or more with sound, 625 s in total |
| Settings | 773 keyframes indexed by eye, then 4K frames at the stretches used (OLED text, LEDs, knob positions) |
| Notes | Transkun on 14 piano and effect windows: notes, estimated velocities, sustain pedal. The same events drive every render |
| Programs | Factory `.ns4p` files converted to JSON, set to the panel state, converted back, rendered with `--program-file` |
| Width | side/mid ratio in dB (does not depend on level) |

What cannot be told from this upload:

| Limit | Effect |
|---|---|
| Much of the video is talk over playing, or a front camera that shows no panel | those parts are not used; settings there are carried from the last close view |
| 4,459 samples sit at full scale; windows have 11 to 17 dB crest | the upload was pushed to full scale and probably limited. No absolute level, compressor or drive comparison |
| Lossy Opus audio, edited video | no bit comparison; decay tails at the edits and under speech are not usable |
| The unit runs a 2023 OS, we model v1.66 | a behaviour change between versions would look like a fault of ours |
| Knob pointers without an OLED value are good to about half a number | delay time, rates and drive were not turned into tests |
| Transcribed velocities and pedal | single windows are weak; the findings rest on many windows or on level-free measures |
| `render-patch --engine lle` renders the built-in engine (`ns4.rs`), and the LLE harness was not rerun | the LLE column below comes from the committed rows of [lle-piano-release-recheck](lle-piano-release-recheck.md) |

Factory programs read on the OLED: A:11 NS4 Palette, A:43 Grand Pad, A:83 Tines Layer, A:88 Spin EP, B:11 Ballad Layer Whl, B:61 HiFi Grand Str, F:56 Hip split. F:54 GuitarChoirBells, F:57 Whistle Lead, G:15 JD-Worship and G:16 are not in the v1.66 backup under those names, so they are the owner's programs; only their readable settings were used.

## 3. Comparisons

Times are video times. "Ours" is the default core render.

| Time | Program or settings | Compared | Result | Confidence |
|---|---|---|---|---|
| 3:56 to 7:09, nine windows | blank program + Royal Grand 3D XL, String Res and Ped Noise on, Medium touch, FX off, Dyn Comp and Unison as on the LEDs | 20 ms envelope correlation and crest, key-up default against `--legacy-piano-keyup` | correlation median **0.66 default, 0.88 legacy**, lower or equal in all nine. Crest minus the recording's: **+8.6 dB default, +3.5 dB legacy** (medians) | medium to high |
| same | same | level change over a key release with the pedal up and no new note (6 releases), 60 ms after against 60 ms before | recording -1.8 dB median (90th percentile -0.8); **default +5.0 (+16.6)**; legacy -0.8 (+3.6) | medium (6 releases) |
| same | same | band shape to 8 kHz, five bands | mean absolute band difference 0.6 to 4.4 dB, median 1.9 | medium |
| 3:56 to 7:09 | Dyn Comp off (LEDs at 5:34) and 3 (5:45, 6:21 on) | level offset recording to render, Dyn Comp 3 windows against off windows | with the legacy key-up: new law 0.7 dB apart, old law (`--legacy-piano-dyn-comp-law`) **6 dB apart** | medium |
| 6:20 to 6:40, 7:04 | Unison 1, 2, 3 (LEDs) | side/mid | recording -5.2, -3.8, -2.2 and -1.5 dB; ours on the same notes -3.4, -2.1, -3.5 and -2.0. Unison 2 and 3 widen ours by 1.1 to 1.7 dB over Unison off on the same notes; the recording's steps are on different notes | low |
| 41:14 to 41:45 | F:54, sample Strings Multi, amp envelope read on the OLED: release 683 ms, 1.05 s, then 1.82 s; attack 0.5 and 2.1 ms | release slope | **1.05 s: recording 54 to 58 dB/s (4 releases), ours 38.5. 1.82 s: recording 30 and 34 dB/s, ours 21.6** | medium |
| 37:03 to 38:14 | G:16, Shape Saw, arpeggiator with pattern | step period, width | step 0.143 s; mono (-45 dB). The rate value is never shown, so it is not compared | not compared |
| 38:28 to 38:50 | same, pan set on pattern steps | width | -4.3 to -4.9 dB: per-step pan works on the unit. Step pan values not readable enough to render | not compared |
| 43:47 to 45:00 | EGrand 3 with JC, electric piano with Small | width | recording -51 to -58 dB (mono); ours mono for every electric and EGrand 3 sample tested | medium |
| 54:13 to 54:47 | Clavinet D6 (OLED: "Clavinet D6 CA"), Twin, drive 5.0, later A-Wah; reverb off | width | recording **-38 to -57 dB (mono)**; ours **-7.4** (dry -7.8) | high for the difference |
| 46:06 to 46:48 | mono electric piano with Small, MOD 2 types by LED | mono or stereo | Phaser, Flanger variation, Vibe variation: mono on both. Flanger: recording -6 to -11, ours -4.4. Chorus variation: -2 to -11, ours +1.4. Vibe: -0.5 to -1.3, ours +1.4 | low to medium (types change between close views) |
| 54:53 to 55:01 | Stage reverb | width | recording -10 dB; ours -3 to -11 (amount 0.8 to 0.5) on a mono source | low (amount not readable) |
| 55:07 to 55:55 | Spring, then Spring variation | width | recording -36 to -37 dB, then -23 to -25; ours on a mono source -30 to -39, then -23 to -31 | medium |
| 49:14 to 50:02 | delay with effects, filter, 100 % wet | echo time, feedback | the echoes cannot be separated from the played rhythm, and no value is on the OLED | not compared |
| 50:31 to 50:57 | compressor, Fast | level | confounded by the upload's limiting | not compared |
| 51:56 to 53:40 | Cathedral, Booth and others | tail length | talk or new notes cover every tail | not compared |

## 4. Where we differ: what the firmware says

### 4.1 Piano key-up

| Check | Outcome | Tag |
|---|---|---|
| Key-up words | at velocity 70 the ARM starts the key-up voice with level word 1.0 against 0.185137 for the note's two voices (Royal Grand 3D XL, note 60). The engine plays that ratio | VERIFIED (ARM run) |
| Does hold time change them? | no: the same words for holds of 200, 2,400 and 24,000 ticks (8 ms, 100 ms, 1 s). The untraced `X` of [piano-release-level](piano-release-level.md) does not depend on hold time here | VERIFIED (ARM run) |
| LLE, same program (C:11 Royal Grand 3D) | level jump at note off: LLE +12.7 dB, native with the firmware key-up +8.2, without it -1.4 (committed rows) | EMPIRICAL |
| Recording | no jump | EMPIRICAL |

So the engine follows the ARM words, and the LLE, which reads the SMP bus **before** the post stage, is even louder. The attenuation the instrument applies must sit at or after that stage, or in how the SMP plays the record, neither of which is traced. Pull request 1594 validated against that same tap. This is the recording that [piano-release-voice](piano-release-voice.md) follow-up 1 and [piano-release-flips](piano-release-flips.md) follow-up 2 asked for.

To reproduce the ARM part, add scenarios `[("on", 70, hold), ("off", 0, 200)]` to `arm_piano_keyup.SCENARIOS` and run it with `--skip-spin --npno "Piano/Grand/Royal Grand 3D XL 6.1.npno"`.

### 4.2 Sample synth release

Our slope is the firmware's own law: the display time is a fall of 40 dB ([synth-env-pass-period](synth-env-pass-period.md) s2, VERIFIED), which is 38 dB/s at 1.05 s and 22 dB/s at 1.82 s. The recording falls about 58 dB per display time. The envelope records are verified; how the SY turns the envelope level into gain for a **sample** voice was not checked here. One sound and one upload, so this is a lead, not a measurement of the law.

Our render: triad at velocity 80, `Program/Bank A/Acoustic Guitar.ns4p` with layer A set to Strings Multi, filter off, release knobs 59 and 67.

### 4.3 Clavinet D6 width

Two readings are open: the two channels of the D6 file are not left and right (the panel's CA/CB/DA/DB name pickup settings), or the amp model sums to mono. Our engine runs the amp per channel. [piano-clav-variation](piano-clav-variation.md) found that the variation changes no ARM word, but it did not run the DSP chips.

## Implications

Fixes worth doing, in order:

| # | Fix | Why |
|---|---|---|
| 1 | Make the firmware key-up level opt-in again (`--legacy-piano-keyup` as the default), or trace the post stage gain of the key-up voice first. Do not tune a level to this clip | audible on every release without the pedal, on 140 factory programs by the sweep of 1594 |
| 2 | Keep the Dyn Comp law default | supported by the recording |
| 3 | Trace the D6 voice on the SMP (per-channel gains) and the input of the amp stage | mono on the instrument |
| 4 | Trace what the SY does with the envelope level of a sample voice | releases about 1.45 times longer than the instrument |
| 5 | Mark or remove `--firmware-piano-dyn-comp` (D450): its premise was a harness error ([piano-dyncomp-soft-release](piano-dyncomp-soft-release.md) s1) and on Royal Grand it rendered Dyn Comp 3 exactly like Off (run before 1594) | a switch that says "firmware" and is not |

## Follow-ups

1. Owner: a direct recording of one note let go without pedal, one analog synth release with the time on screen, and a Clavinet D6 with and without an amp model.
2. Rerun the key-up comparison when the post stage gain is known.
