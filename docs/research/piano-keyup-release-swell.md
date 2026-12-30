# Piano release "wuup" (issue 1721): the key-up sample swells back

- **Checked:** 2026-12-26, tags `v0.1.17` and `v0.1.18`, `main` at `e6a25931`, OS v1.66.
- **Sources (local, never committed):** factory bank v1.66, OS v1.66 update file, ARM harness (`tools/arm_piano_keyup.py`), LLE (`lle_engine_run`, SMP bus tap).
- **Question:** why does every piano release in the v0.1.18 plugin make a sweep-like "wuup", and does the firmware do the same?

## 1. Cause

The firmware key-up level, default since D1594. No pitch moves: the partials keep their frequencies and the level swells back over the first 20 to 60 ms after the key-up.

Engine renders, note 60, velocity 100, released at 1 s, nine factory piano programs. EMPIRICAL.

| Check | Result |
|---|---|
| v0.1.18 default, loudest 20 ms after the key-up over the 50 ms before it | +5 to +22 dB |
| v0.1.18 `--legacy-piano-keyup` | -2 to +7 dB |
| v0.1.18 `--legacy-piano-dyn-comp-law` | release as the default |
| v0.1.17 default | release decays from the held level, no swell |
| 44.1, 48, 96 kHz; blocks of 1, 16, 32, 64, 512 frames | same within 0.5 dB (three programs) |
| Soft Release, soft pedal, Dyn Comp 3 (Felt Upright, Velvet Grand) | still +12 to +17 dB |
| Plugin note-off path, voice stealing, string resonance | not involved: one note on a bare engine shows it |
| Sample loop and pitch at release | the key-up stroke does not loop; no pitch change in the spectrogram |

## 2. It grows with the hold time

The level word does not depend on how long the key was held.

- **ARM:** every SMP write of the note-off is identical for holds of 8 ms and 1 s (Velvet Grand, velocity 90). With the tick counter moved 100 s forward, the key-up voice words are the same too. VERIFIED (ARM run).
- **LLE** (ARM and SMP code, bus tap), rise at key-up over the 40 ms before it:

| Hold | LLE | Native v0.1.18 law | Native old law |
|---|---|---|---|
| 0.33 s | +7.2 to +11.1 dB | +4.8 to +9.7 dB | -1.1 to -0.5 dB |
| 4 s | +37 to +41 dB | +29 to +32 dB | +13 to +16 dB |

Programs: Astoria Grand, Felt Upright, Velvet Grand. After 4 s the key-up is as loud as the strike or louder.

So the port follows the firmware voice path. The instrument does not sound like that in three sets of recordings ([walkthrough-video-hardware-check](walkthrough-video-hardware-check.md), [ep-classics-demos](ep-classics-demos.md), [web-recordings-piano-fx](web-recordings-piano-fx.md)). What lowers the key-up on the instrument is not traced; the post stage did not change the relation at the hold tried here or in [ep-classics-demos](ep-classics-demos.md).

## 3. All factory piano programs, before and after

Note 60, velocity 100, 48 kHz: loudest 20 ms in the first 140 ms after the key-up over the 50 ms before it, in dB (median / 90th percentile / max). `main` at `9cdbb32f` (after D1726). Programs silent at the key-up are left out. EMPIRICAL.

| Programs | Hold | `main` (firmware key-up) | Previous key-up | Previous key-up times the fade (D1760) |
|---|---|---|---|---|
| 83 piano-only | 1 s | +15 / +25 / +39 | +2 / +8 / +14 | +1 / +6 / +12 |
| 81 | 4 s | +32 / +43 / +58 | +16 / +26 / +32 | +9 / +15 / +22 |
| 75 | 8 s | +49 / +61 / +64 | +33 / +45 / +52 | +9 / +16 / +22 |
| 155 with a piano | 1 s | +14 / +23 / +39 | +1 / +7 / +14 | +0 / +5 / +12 |
| 153 | 4 s | +26 / +42 / +58 | +9 / +24 / +32 | +3 / +14 / +22 |
| 146 | 8 s | +42 / +60 / +64 | +24 / +43 / +52 | +3 / +15 / +22 |

The previous key-up also jumps after a long hold. The fade scaling takes out what the envelope knows (hold decay `F+7`, loop decay `F+6`). The rest is the sample's own decay as recorded, which the envelope does not carry.

## 4. Where the instrument turns it down: partial trace

The one untraced input of the key-up level is `X` of `F15 = level_q23(rec[0x5E] + 2 X - 2 b)` ([piano-release-level](piano-release-level.md)). At note-off the selector `0xC00A22B0` returns it from its object's field `+0x24`, which the voice method copies (`0xC00A8BD4`) from field `+0x24` of the voice parameter object. It read 5 at strike velocities 20 and 127 (ARM run, Velvet Grand, note 60). What writes that field is not traced. No ARM word seen here depends on the hold time (section 2), and the harness has no SMP or post stage replies, so a readback from a DSP cannot be ruled out. The SMP record handler and the output stages are still open.

## 5. Route to a fix: firmware exhausted, law on the measured output (D1847)

Checked 2026-12-27.

| Candidate | Finding |
|---|---|
| ARM level words | Same for every hold (section 2) |
| ARM traffic during a hold (note 60, velocity 90, Velvet Grand) | Writes in the first ticks after the strike and to the post stage (`0xB2xxx`); after about 0.3 s only three addresses, none a piano voice record. No time-dependent input found. EMPIRICAL (ARM run) |
| ARM reading the voice level back from the DSP | The DSP link has a 3-word read port ([dsp-rx-protocol](dsp-rx-protocol.md)); no key-up word depends on anything that changes with the hold. The harness gives no DSP replies, so this stays open |
| SMP record and post stage | The LLE runs the SMP code and swells (section 2); the post stage is linear for note and key-up alike |

**What blocks the firmware law:** every emulated path gives the key-up at full level. Settling it needs an observation of the instrument that separates the key-up: a dry recording of one key let go after 1, 4 and 16 s, or a read of the SMP voice gains on hardware.

## 6. Before and after (D1847)

155 factory programs with a piano layer, note 60, velocity 100, 48 kHz, holds of 1, 4, 8 and 16 s, the key let go directly or held by the sustain or sostenuto pedal and lifted. Value: loudest 20 ms in the first 140 ms after the lift over the 50 ms before it, dB (median / 90th percentile / max). `n` leaves out programs silent at the lift. Pedal Noise is off in all three builds (below). EMPIRICAL.

Builds: `main` at `e82bfb46` (envelope scaling, D1760), the capped law, and the same commit as the capped law with no key-up sample at all.

83 piano-only programs:

| Case | n | `main` (D1760) | Capped (D1847) | No key-up sample |
|---|---|---|---|---|
| Key 1 s | 83 | +0.5 / +6.0 / +12.3 | -0.9 / +1.0 / +5.3 | -1.1 / -0.1 / +3.6 |
| Key 4 s | 81 | +8.9 / +15.5 / +22.2 | -0.6 / +1.5 / +11.5 | -0.8 / +0.7 / +6.3 |
| Key 8 s | 77 | +9.2 / +15.6 / +22.0 | -0.8 / +1.3 / +7.3 | -1.0 / -0.0 / +7.6 |
| Key 16 s | 4 | -0.3 / +4.4 / +6.3 | -0.9 / +4.5 / +6.6 | -0.8 / +4.5 / +6.7 |
| Sustain lift 1 s | 83 | +1.2 / +5.6 / +11.5 | -0.7 / +1.7 / +3.6 | -1.1 / +0.5 / +3.4 |
| Sustain lift 4 s | 82 | +8.9 / +15.2 / +22.2 | -0.6 / +1.0 / +7.6 | -0.9 / +0.6 / +6.7 |
| Sustain lift 8 s | 75 | +8.7 / +17.4 / +22.0 | -0.6 / +1.1 / +9.8 | -0.9 / +0.5 / +6.5 |
| Sustain lift 16 s | 4 | +0.3 / +5.0 / +7.0 | +0.4 / +4.9 / +6.5 | -0.2 / +4.7 / +6.7 |
| Sostenuto lift 1 s | 83 | +0.6 / +6.7 / +9.6 | -0.9 / +1.1 / +6.2 | -1.2 / +0.3 / +4.6 |
| Sostenuto lift 4 s | 81 | +9.0 / +15.2 / +24.6 | -0.5 / +1.4 / +7.5 | -0.8 / +1.0 / +4.7 |
| Sostenuto lift 8 s | 75 | +9.3 / +17.0 / +21.9 | -0.9 / +2.5 / +6.6 | -1.0 / +1.3 / +6.9 |
| Sostenuto lift 16 s | 4 | -0.1 / +1.0 / +1.4 | -0.8 / +0.2 / +0.4 | -0.8 / -0.0 / +0.2 |

All 155. The `main` column is left out: synth code changed between the two commits, and mixed programs carry their synth layers into the measure.

| Case | n | Capped (D1847) | No key-up sample |
|---|---|---|---|
| Key 1 s | 155 | -0.8 / +1.4 / +12.3 | -1.1 / +0.6 / +12.3 |
| Key 4 s | 153 | -0.6 / +1.6 / +11.5 | -0.8 / +1.7 / +10.3 |
| Key 8 s | 148 | -0.7 / +1.8 / +7.3 | -1.0 / +1.6 / +7.6 |
| Key 16 s | 59 | -0.7 / +2.8 / +6.6 | -0.7 / +2.8 / +6.7 |
| Sustain lift 1 s | 155 | -0.7 / +1.3 / +4.1 | -1.0 / +0.6 / +3.9 |
| Sustain lift 4 s | 154 | -0.7 / +1.6 / +22.5 | -0.8 / +1.6 / +22.5 |
| Sustain lift 8 s | 146 | -0.7 / +2.0 / +21.3 | -0.9 / +1.6 / +21.3 |
| Sustain lift 16 s | 59 | -0.3 / +3.2 / +35.8 | -0.3 / +3.2 / +35.8 |
| Sostenuto lift 1 s | 155 | -0.8 / +1.1 / +9.9 | -1.1 / +0.8 / +9.9 |
| Sostenuto lift 4 s | 148 | -0.5 / +2.0 / +7.5 | -0.8 / +1.5 / +7.0 |
| Sostenuto lift 8 s | 136 | -0.9 / +2.4 / +7.5 | -1.0 / +1.6 / +7.5 |
| Sostenuto lift 16 s | 13 | +0.0 / +1.0 / +1.1 | +0.2 / +1.1 / +1.1 |

Counts over 1,481 program, hold and lift cases:

| Rise above | Cases (programs) | Of which the key-up adds over 1 dB |
|---|---|---|
| 0 dB | 461 (110) | 119 (46) |
| 1 dB | 250 (78) | 65 (27) |
| 3 dB | 85 (38) | 27 (13) |
| 6 dB | 24 (11) | 10 (5) |

- The range of the recordings (about 0 to -4 dB) is not met by every program. Most rises over it are there with no key-up sample: effects on a faded tail, and synth layers in mixed programs (`Boxxx`: up to +36 dB with no piano key-up).
- What the key-up still adds is mostly on tails 60 to 85 dB down, through effects. Largest: `Spin Wurly II`, +11.5 dB against +6.3 at 4 s.
- **Pedal Noise** is a separate modelled sound and is left on by programs that set it. At a lift over a faded note it reads far louder than the note: `French Harpsi`, sustain lift after 4 s, -30 dB over -85 dB. It is not part of this change.
- Not run: the 17 clip guard (D22) renders synth clips only and the clips are local to the owner. No recording was compared again.

## 7. The firmware route: the key-up reads the note's level from the SMP

Checked 2026-12-27. This corrects sections 4 and 5: "no firmware path" was wrong, because every harness stubs the DSP read-back.

| Step | Finding | Status |
|---|---|---|
| Read | At note-off the ARM calls `0xC00B6B34`, which reads one word of SMP `DM 0x92772 + voice / 2` through the read-back channel `0xC0066E64` and takes a signed dB byte | VERIFIED (ARM run, listing) |
| Law | `0xC003A93C..0xC003AA5C`: over the note's voices, `X = -5 * byte`, byte held in `-96..=-1`, smallest `X` (loudest voice) | VERIFIED (listing) |
| Effect | Reply 0, -10, -20, -40 dB: `F15` = 1.0, 0.406, 0.128, 0.0182 (Velvet Grand Med, note 60, velocity 90) | VERIFIED (ARM run, faked reply) |
| Source | The SMP loop at byte offset `0x380DEA` of its image converts each voice's level to dB (6 dB per leading bit plus a table) into `DM 0x92772..` | EMPIRICAL (listing, probe) |
| Meter | LLE, Velvet Grand held: -14 dB at 0.1 s, -22 at 0.5 s, -27 at 1 s, -35 at 2 s, -44 at 4 s; `0xA0` = free voice | EMPIRICAL (`tools/lle_piano_meter.py`) |
| Engine | The peak of the engine's own voice (sample times amplitude times envelope) is within 3 dB of those, no offset | EMPIRICAL (test `the_engine_meter_follows_the_smp_meter_on_velvet_grand`) |

`X` also picks the key-up stroke on grands and uprights (selector `0xC00A22B0`, listing). With `b` the per key byte sum, `t` the velocity position and `A = X_dyncomp(t) - t` (stored at note-on, `0xC00AA63C..0xC00AA6D4`): `off = min(X - (60 - b) / 2 - A, 249)`, then `max(0, off) - rec[0x33]`, and a positive result is added to the start position before the retry loop on record byte `0x05`. So a faded note plays a louder stroke at a lower level word. `F15` from `tools/arm_piano_keyup.py --meter-db` (VERIFIED, ARM run with a faked reply; the engine gives the same 25 words, test `key_up_words_at_faded_meter_readings_equal_the_arm`):

| Sound, note, velocity | -1 dB | -20 dB | -30 dB | -40 dB | -60 dB |
|---|---|---|---|---|---|
| Velvet Grand Med 6.1, 60, 90 | 1.000 | 0.1279 | 0.0514 | 0.0182 | 0.00180 |
| Velvet Grand Med 6.1, 60, 20 | 1.000 | 0.1830 | 0.0576 | 0.0182 | 0.00180 |
| Velvet Grand Med 6.1, 60, 127 | 0.922 | 0.1153 | 0.0514 | 0.0182 | 0.00180 |
| Velvet Grand Med 6.1, 48, 90 | 1.000 | 0.1279 | 0.0502 | 0.0177 | 0.00176 |
| Black Upright Med 6.1, 60, 90 | 0.841 | 0.1027 | 0.0398 | 0.0125 | 0.00124 |

Open: the meter's ballistics and which byte of a word belongs to which voice; a flag (`[core + 0x44]`) that reads a table instead below about -43 dB was 0 in every run; interrupt 14 of the ARM was not exercised.

LLE gap: the unicorn harnesses and `lle_engine_run` with the live return off (`NS4_LLE_LIVE_RETURN=0`; off was the default until D2033) answer `0xC0066E64` with 0, so their key-ups stay at the -1 dB level. Release comparisons against them are not valid for the key-up. With `--live-return` (on for the census oracle's piano runs) the key-up follows the meters ([lle-live-return-piano-keyup](lle-live-return-piano-keyup.md)).

## 8. Before and after (D1912)

Same method as section 6 (155 programs, Pedal Noise off), all three builds on the same `main`. Builds: `main` with the D1847 cap, the firmware law (D1912), and no key-up sample at all. 83 piano-only programs, median / 90th percentile / max:

| Case | n | D1847 cap | Firmware law (D1912) | No key-up sample |
|---|---|---|---|---|
| Key 1 s | 83 | -0.9 / +1.1 / +5.3 | -0.8 / +1.4 / +3.6 | -1.1 / -0.1 / +3.6 |
| Key 4 s | 81 | -0.6 / +1.5 / +11.5 | -0.2 / +1.6 / +8.0 | -0.8 / +0.8 / +6.3 |
| Key 8 s | 76 | -0.8 / +1.2 / +7.3 | -0.6 / +2.0 / +7.5 | -1.0 / -0.2 / +7.6 |
| Key 16 s | 4 | -0.9 / +4.5 / +6.7 | -0.5 / +4.9 / +6.7 | -0.8 / +4.5 / +6.7 |
| Sustain lift 1 s | 83 | -0.7 / +1.5 / +3.7 | -0.9 / +1.3 / +4.4 | -1.0 / +0.5 / +3.4 |
| Sustain lift 4 s | 82 | -0.6 / +0.7 / +7.6 | -0.4 / +1.1 / +8.5 | -0.9 / +0.4 / +6.7 |
| Sustain lift 8 s | 76 | -0.6 / +1.2 / +9.8 | -0.4 / +2.3 / +9.7 | -0.9 / +0.5 / +6.6 |
| Sustain lift 16 s | 4 | +0.4 / +4.9 / +6.5 | +2.0 / +5.6 / +6.7 | -0.2 / +4.7 / +6.7 |
| Sostenuto lift 1 s | 83 | -0.9 / +1.0 / +6.2 | -1.0 / +1.1 / +4.6 | -1.1 / +0.1 / +4.6 |
| Sostenuto lift 4 s | 81 | -0.5 / +1.4 / +6.7 | -0.2 / +1.4 / +4.8 | -0.8 / +0.9 / +4.7 |
| Sostenuto lift 8 s | 75 | -0.9 / +2.5 / +6.6 | -0.7 / +2.8 / +6.8 | -1.0 / +1.3 / +6.9 |
| Sostenuto lift 16 s | 4 | -0.8 / +0.2 / +0.4 | -0.6 / +0.6 / +0.8 | -0.8 / -0.0 / +0.2 |

Over 1,481 program, hold and lift cases of all 155:

| Rise above | D1847 cap: cases where the key-up adds over 1 dB (programs) | Firmware law |
|---|---|---|
| 0 dB | 112 (45) | 267 (80) |
| 1 dB | 59 (24) | 165 (68) |
| 3 dB | 26 (13) | 37 (22) |
| 6 dB | 8 (5) | 12 (7) |

- The medians are within 0.6 dB of the no-key-up build, except the 16 s sustain lift (4 programs, 2.2 dB above it). No swell that grows from 1 to 8 s.
- The firmware law is louder than the cap on many faded notes, mostly through effects. It is not tuned down to the range.
- Without the meters (v0.1.18, sections 1 and 2) the same release rose 9 dB and more in the median after 4 s.
- Measured 2026-12-27 on `main` at 064c7b090 (with pull request 1907), with the key-up record moved by `X` (section 7).
- Render settings: 48 kHz, blocks of 64, note 60, velocity 100, the engine set up as the plugin sets up a fresh one. A lift is measured after 1, 4, 8 and 16 s. The harness is a scratch program and is not committed; an independently rebuilt one did not reproduce the D1847 cap column.

## Reproduce

```bash
ns4 render-patch "Program/Bank A/Felt Upright.ns4p" --backup "$B" --frames 96000 --hold 48000 --wav out.wav [--piano-keyup-fw]
```

ARM: add `[("on", 90, hold), ("off", 0, 2000)]` to `arm_piano_keyup.SCENARIOS`. LLE: `tools/lle_full_census.py` with `NOTE_OFF` moved later.

## Implications

- The default key-up is the firmware record at the level of the note's meter (D1912); the cap of D1847 is left for sounds without a record.
- The key-up level is the default again (D1912 replaces [D1760](../decisions/D1760-piano-key-up-level-is-opt-in-again.md)).
- An LLE bus tap match does not show that the instrument sounds that way.

## Follow-ups

1. Find what attenuates the key-up on the instrument (SMP record or a later stage).
2. A dry recording of one note held long and let go.
3. The programs still above the range (section 6, bean `ns4-m2rq`).
4. Pedal Noise level at a lift over a faded note, and whether a sostenuto lift makes noise on the instrument.
