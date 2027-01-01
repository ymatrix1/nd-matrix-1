# Audio parity: what is still open (consolidated list)

- **Checked:** 2026-12-27 (section 6 on `df9a4ac2`; section 5, the rows that cite it and the completed app items; the rest 2026-12-25 and 2026-12-26)
- **Sources:** [data/census-2026-12-27.csv](data/census-2026-12-27.csv), [data/census-2026-12-27-gaps.csv](data/census-2026-12-27-gaps.csv), [data/census-2026-12-27-switches.csv](data/census-2026-12-27-switches.csv) (section 5), [data/census-2026-12-27b.csv](data/census-2026-12-27b.csv) (section 6, `df9a4ac2`); `main` at `3332c278` for the census of section 5, `df9a4ac2` for section 6, and the open PRs named below; code under `crates/`; `.beans/`; [data/census-2026-12-24.csv](data/census-2026-12-24.csv) (run at `d89ca1f5`, before some later merges), [synth-census-1224-causes](synth-census-1224-causes.md), [census-worst-programs-1224](census-worst-programs-1224.md), [feature-gap-census](feature-gap-census.md), [synth-unison-width](synth-unison-width.md). Section 5 was built and rendered for this pass; the other sections were not re-measured.
- **Question:** what is still left to port, and what is wrong or missing in the LLE?

**Cat:** **a** not ported, **b** ported but opt-in, **c** LLE / oracle fault, **d** real-time cost, **e** needs a hardware recording, **f** needs the owner.

All dB figures are native against the LLE, not against hardware, unless said otherwise. Program counts are of the 384 factory programs and count programs that use a feature, not programs where it is audible. Old row numbers are kept (`#`) because other notes cite them.

## 1. Open items, ranked by audible gain and programs affected

| Rank | # | Item | Cat | Programs, size | What is open |
|---|---|---|---|---|---|
| 1 | 10, 13, 18, 22 | Synth switches still opt-in: `--synth-fw-cutoff`, `--synth-unison-sync`, `--synth-drive-filter-off` | b, f, e | Cutoff: 59 programs closer and 11 further over the full bank on 2026-12-30; opt-in by the owner's veto after listening, and the 17-clip guard fails ([synth-fw-cutoff](synth-fw-cutoff.md) section 6). Unison sync moves nothing with the OS update file; the LLE refutes `--synth-drive-filter-off` ([synth-filter-drive](synth-filter-drive.md)) | `fw-fm`, `filter-drive`, `lfo-unipolar` and `stage3` are default since [D1595](../decisions/D1595-five-synth-switches-default.md). Cutoff: [synth-fw-cutoff-clips](synth-fw-cutoff-clips.md) |
| 2 | 3, 25 | Piano and organ level as the firmware sets them | b, f, e | 185 change; piano and B3 about 7 dB quieter; piano median +7.9 to +0.8 dB. Organ moves further from the hardware clips | Default since D1486 (#1486 merged). Against the 2026-12-27 census the organ opt-outs move 25 programs closer and 5 further, the piano FX1 opt-out 9 closer and 63 further (section 5.3): the LLE supports the piano part and not the organ part. Farfisa native model +5.2 and +7.0 dB; `--farfisa-processor on` reads -0.0 and -0.1 dB (2 programs, [farfisa-level](farfisa-level.md)), default not flipped; clips at a known fader |
| 3 | SUPER | Synth Unison width: what is left after the stage Unison (default with the OS update file, D1666) and `fw-fm` (default, D1595) | b | 135 programs use Unison; 12 dry and 6 with effects over 10 dB in width; without the file 53 and 19 | Census and CPU cost: [synth-unison-census](synth-unison-census.md) (stage Unison about 2 % CPU, firmware FM about 19 % on FM Unison programs). `--synth-layer-pan` (PR #1984) and `--sample-unison-fw` close 6 of the 15 programs over in either render; stacked layer phases ported opt-in, `--synth-voice-channels` ([synth-voice-channels](synth-voice-channels.md)); nine not traced |
| 4 | 12, 26 | Piano release, key-up, Soft Release, Dyn Comp, Unison, String Res | b, a, c, e | 272 piano; 45 of 79 piano-only over 10 dB in tail; String Res 223; Dyn Comp 71 | Dyn Comp law is default; the key-up level is the default again since D1912 ([piano-keyup-release-swell](piano-keyup-release-swell.md), [piano-release-flips](piano-release-flips.md); 5 effect programs clamp a few samples). Release time, shaped release, Soft Release and Unison stay opt-in; 2026-12-29: against the LLE with the live key-up the shaped release moves 28 of 67 piano-only programs closer and none further, with release time 49 and 3, and `--firmware-piano-timbre` takes the Clavinet level gap from 10.5 to 2.0 dB ([piano-release-lle-2026-12](piano-release-lle-2026-12.md); the D22 guard is not run); resonance voices opt-in (A/B open; their release and the build at a pedal lift follow the firmware since D1907 and D1924, reuse of quiet voices not ported; 2026-12-27: their gain was 12 dB low, fixed, and with one held key they are within 1.6 dB of the LLE, [piano-resonance-voices](piano-resonance-voices.md) s10)); 2026-12-26: the shaped release takes Clav LFO Wah 6.8 to 0.4 and Amped Phase Clav 3.8 to 0.8 |
| 5 | 2 | Sample Unison neighbours and Mono / Legato octave slots: `--sample-unison-fw`, `--sample-octave-slots-fw` | b, f, e | zone, pitch and loop are default ([D1769](../decisions/D1769-firmware-sample-pitch-and-loop-default.md)); Unison on a sample layer in 17 programs of the census | Pan word order, the ramp at a change of slot and the silent slot's read step are measured and ported ([synth-sample-slot-fade](synth-sample-slot-fade.md)); Unison changes of slot or setting on a held note are ASSUMED (OQ80). Both stay opt-in until the D22 guard |
| 6 | 9 | B3 processor, scanner, Leslie | b, d, e | B3 24: level -3.7 to -1.4 dB median, colour 7.4 to 4.6 dB with processor and scanner | B3 processor and Leslie flips (CPU: +0.52 and +0.15 ms per block, one core, lowest p50); percussion harmonic line against the LLE; single-note and percussion recordings. Scanner default done (D1827), Leslie equations done ([organ-row9-status](organ-row9-status.md)). 2026-12-27: what keeps each path opt-in, with block times and instruction counts (not for exact Bass or `organ-b3-exact`), in [organ-leslie-budget-2026-12-27](organ-leslie-budget-2026-12-27.md) (workers on, means: its costs are on another basis) |
| 7 | 7 | Reverb | b, e, f | SHARC bounds rule: 0 at the default | `--fx-reverb-sharc-bounds` (D1243) changes no default render under the firmware words ([fx-rvbmulti-bounds](fx-rvbmulti-bounds.md)); tail and wet level need hardware. Firmware reverb, ring words and Spring colour are default |
| 8 | 6 | Mod 2 words and rate | b | 158; rate done | The 1.106x corner error at 48 kHz is closed: the Mod 2 frame rate switch is default, as are the Mod 2 unit words switch and the synth vibrato law (D1467; the rate is checked by `at_48_khz_the_response_in_hertz_is_the_one_at_the_frame_rate`). The 40 bit CHOR variation is the default since D1913 (`--legacy-chorus-ext40`, [fx-chor5-ext40](fx-chor5-ext40.md)) |
| 9 | 8, 19 | Sustain hold and re-strike, arpeggiator step law | b, f, e | CC64: 288 synth; arp about 21 (timing correlation 0.38 to 0.72) | Re-strike and the 48 voice pool are default on every layer, sample layers with their 56 records included (D1599, D1689, [synth-voice-pool](synth-voice-pool.md) s2.4). The hold switch stays opt-in: untested corners ([synth-sustped](synth-sustped.md) s6). `--synth-arp-step-law` (#1568); release and gate recordings. The sustain pedal itself is default |
| 10 | 17, 20 | PUMP restart, wavetable bank | b, f | 2; 12 (without the OS file) | FX defaults are all default (D308, D410); the compressor position is the firmware's (D1288) and its call rate is default (D1588). D127 is `proposed` |
| 11 | 16, 27 | Real time: B3 Bass and Farfisa stages; LLE as a live engine | d, f | 6; LLE NO-GO | Fast Bass at 0.81 ms paced is accepted (D1489, owner 2026-12-25: no new thread, no added latency). Exact Bass and one core still over; Phase 8 gates. 2026-12-27: what keeps each path opt-in, with block times and instruction counts (not for exact Bass or `organ-b3-exact`), in [organ-leslie-budget-2026-12-27](organ-leslie-budget-2026-12-27.md) |
| 12 | 4, 5, 11 | Aux KB / Extern velocity curves; mouse velocity | b, e, f | no factory size | `--firmware-velocity-curves`; D084 is `proposed` |

Also open, not sized: delay feedback effects (`ENS`, `VIBE`, `CHOR`, `SPACE` default since D1592, `FLAM` since D1993; a hardware note would confirm that the dry note is processed, e). The delay words per effect type (feedback all-pass corners, `FLAM` left feedback) are ported opt-in, `--fx-delay-fb-type-words` ([fx-delay-fb-type-words](fx-delay-fb-type-words.md), b).

Not ported outside the audio engine: MIDI and menu gaps (`ns4-m1dv`, in progress). Host parameters for synth, organ and piano (`ns4-4w9l`, `ns4-h7he`) and the Clav rocker in the Modern UI (`ns4-r0ck`) are done.

## 2. LLE and oracle faults (they limit every comparison above)

| Fault | Effect | State |
|---|---|---|
| Piano played through a unity tap before the SMP post stage | **Closed for `lle_engine_run` and the census** (D1768): the accelerator runs by default and closed gates are the playing state. To Rotary and `lle_golden` without the accelerator still tap. Releases, Wah, comp and amp not yet judged; census rerun ([lle-piano-post-stage](lle-piano-post-stage.md) s4) | [lle-piano-post-stage](lle-piano-post-stage.md) |
| Native LP24 / HP24 amp on synth units was an octave low (found by the oracle at the firmware FX rate) | **Closed** by [D1761](../decisions/D1761-synth-unit-lp24-hp24-at-twice-the-frame-rate.md) (bean `ns4-lph2`): synth units run the pair at `2F`; the census rows of section 5 predate it | [lle-fx-defaults](lle-fx-defaults.md) s1.3, [amp-types-789](amp-types-789.md) s11 |
| Synth Amp Sim images; full-wet delay gives no echo | Wrong synth FX outliers | the Amp images run by default (`NS4_LLE_FX_FIR=0` opts out, [lle-fx-defaults](lle-fx-defaults.md) s2); the PRU0 delay path runs by default (`NS4_LLE_PRU_DELAY=0` opts out, `ns4-orcl`) and J3 Super Sawz sounds (score 2.4); RoomUpright Whl and DistantGrand (piano) sound through the post stage ([lle-piano-post-stage](lle-piano-post-stage.md)) |
| 9 to 18 kHz on the firmware routing (was: native synth 26 dB, sample 22 dB under) | Mostly harness, fixed. Saw, pulse and triangle: native takes twice the firmware's increment, opt-in `--synth-osc-stage-rate`. Other waves and the organ not attributed | [synth-osc-stage-rate](synth-osc-stage-rate.md) |
| SY samples: the census rows for sample layers predate the chain that reads each program's own files ([sy-chain-sample-file](sy-chain-sample-file.md)) and were not re-measured | Sample rows unreliable until re-run | `ns4-lla7` |
| The synth tap reads the strip bus behind the amp stage since 2026-12-27 and releases; it has no layer level, pan or effects. `org1` / `org2` voices render nothing | Release checks work with the tap or the routing; large chords are short of voices | [synth-voice-output-stage](synth-voice-output-stage.md) s3 |
| Vox silent in `lle_golden` without `NS4_LLE_FW_ROUTING=1`: `pno1` renders it, the assumed routes do not carry it through the FX cores (not a tap fault; `lle_engine_run` takes the firmware routing by default) | Golden organ rows need the opt-in | `ns4-xic0`, [lle-fx-defaults](lle-fx-defaults.md) s4 |
| Piano and synth in one LLE run | **Closed** (D1768), no stand-in | [lle-piano-post-stage](lle-piano-post-stage.md) |
| Piano To Rotary plays in the census by default (`NS4_LLE_TO_ROTARY=0` opts out); the FX to PNO wire is ASSUMED and the firmware routing has no rotary bus | Rotor Clav, Rotor EP | [lle-fx-defaults](lle-fx-defaults.md) s4, [lle-piano-to-rotary](lle-piano-to-rotary.md) |
| SMP ring: all units reach FX at the firmware FX rate, the default (2 of 4 a pass with `NS4_LLE_FX_FW_RATE=0`; the SY ring drops nothing since D1213); host scale unknown; the three-zone program's 1.7 semitones are most likely a 48 kHz read of a 43,402 Hz WAV | Levels are relative only | OQ89, OQ98, `ns4-7d2q` |
| Live LLE: clock domains, inter-chip latency, message timing, DAC edge | Not a real time or absolute reference | `ns4-lla4` to `ns4-lla9` |

## 3. Needs a hardware recording (e)

Organ and piano level at a known fader (OQ86); reverb tail and wet level; single-note B3 and percussion; Vox attack; arp gate length; sustain release timing; FM and WAVE programs; filter rows and HighPass drive; piano filters and panel wheel; effect cabinets. None blocks the porting in section 1. Ranked needs and candidate videos (judged from title and description only): [orchestration-notes-2026-12](orchestration-notes-2026-12.md) s5.

## 4. Closed since the previous list

| # | Item | Why |
|---|---|---|
| 1 | Synth layer level law | Default (D87); only the DSoundman fader taper needs hardware |
| 11 | Synth velocity, including the envelope velocity | Default |
| 23 | Treble excess | Rate match and LP24 / HP24 pair are default; one A:25 clip score left |
| 24 | Chain tap coverage | Superseded by the 384 program full-sound census |

Rows 6 (Mod 1 laws and call rate), 8 (sustain pedal), 17 (PUMP clock law) and 19 (arp range and accent) are now default except for the switches named in section 1. Row 15 (transcription tooling) is not an audio gap; it waits on the owner.

SUPER 2..4 stereo width (2026-12-24): **closed by #1452.** The port read the boot wavetable for all three waves and picked its band one octave high; with the wave's own registry table (from the user's OS image) and the right pitch, level and width at Unison 1 and 3 match the LLE within 0.1 dB and 1 dB when rendered with `--synth-stage-unison --synth-unison-weights --synth-unison-sync` (the first and last are off by default; no LLE level or width comparison at default options is recorded, so the default table and pitch change rests on the input tracing) ([synth-stage-unison](synth-stage-unison.md), "SUPER 2..4 inputs"). Still open: the SUPER 4 layer of Lush Pluck showed no stage run in the LLE. Also open: the WAVE bank (`synth/fw_wave.rs`) passes `2 i_sy` to its band index and fade; not checked for the same octave error. Needs N.

## 5. Census of 2026-12-27

Native core against the LLE over the 384 factory programs, v1.66, MIDI 60 velocity 100, `tools/lle_full_census.py` and `tools/lle_census_metrics.py`.

| Setting | Value |
|---|---|
| Code | `main` `3332c278`. [D1595](../decisions/D1595-five-synth-switches-default.md) (four synth switches default) merged after it and is **not** in these numbers; section 5.3 shows what each of the four moves |
| Oracle | `NS4_LLE_FX_FW_RATE=1`, `NS4_LLE_FX_FIR=1`, `NS4_LLE_TO_ROTARY=1`; `NS4_LLE_PRU_DELAY` off |
| After this run | `main` made the FX rate, FX FIR, PRU delay and firmware routing LLE defaults ([lle-fx-defaults](lle-fx-defaults.md)) set the piano key-up level back to opt-in (D1760, since replaced by D1912) and made firmware sample pitch and loop default (D1769). None of this is in these numbers; the PRU delay was off here |
| Like-for-like run | every piano program in the default configuration, as on 2026-12-24 |
| Main run | the like-for-like run with piano-only programs replaced by a `--piano-post-stage` run (their own level median) |
| Score | worst of level/3, colour/4, tail/10, width/10 dB after the level offset; 1 or under is inside every limit; "large gap" is 3 or more |

### 5.1 Against the old numbers

| | 12-24 | 12-26 main | 12-27 main | 12-26 like-for-like | 12-27 like-for-like |
|---|---|---|---|---|---|
| Scored | 373 | 374 | 374 | 376 | 376 |
| Inside the threshold (score 1 or under) | 51 | 84 | **114** | 67 | **89** |
| 1 to 3 | 234 | 214 | 191 | 231 | 215 |
| 3 to 6 | 76 | 67 | 60 | 69 | 63 |
| 6 or more | 12 | 9 | 9 | 9 | 9 |
| Median score | 1.88 | 1.62 | 1.57 | 1.75 | 1.65 |
| Level over 3 dB (effects on) | 177 | 180 | 176 | 193 | 191 |
| Colour over 4 dB | 243 | 199 | 194 | 220 | 215 |
| Tail over 10 dB | 56 | 49 | 16 | 57 | 18 |
| Width over 10 dB | 66 | 60 | 44 | 61 | 46 |

The level limit is relative to the median native-minus-LLE gap of each run, and the LLE host scale is unknown.

### 5.2 Regressions since 2026-12-24

69 programs of the like-for-like run score worse than on 2026-12-24 by more than 0.25. Each was rendered again with the native build of 2026-12-24 (`d89ca1f5`) against the oracle renders of this run, which separates native changes from LLE changes.

| Group | Programs | What moved | Verdict |
|---|---:|---|---|
| Organ | 15 | Native level about 7 dB lower ([D1486](../decisions/D1486-piano-and-organ-level-as-the-firmware-sets-them.md)); the organ opt-outs bring most back | Intended default. The LLE disagrees with it; D1486 rests on the firmware and hardware clips |
| Piano only | 14 | Native level changed (D1486); the LLE renders are at the same level as on 2026-12-24 | Intended default: `--legacy-piano-fx1` scores further on 63 programs and closer on 9 (5.3) |
| LLE side | 33 | The old native build scores as badly against the new LLE renders as the new one does | Not a native change. The oracle switches and the mixed-program renders differ between the runs; the single commit on the LLE side was not traced |
| Synth, native | 7 | See below | |

Of the 7 synth cases, `Dance Lead` was bisected (`d89ca1f5..main`): the dry colour gap first grows at `5e448d15` ("SUPER 2..4 load their own table at the stage pitch", [#1452 row in section 4](#4-closed-since-the-previous-list)), 16.9 to 19.8 dB, and is 22.2 dB on `3332c278` (the later step was not bisected). That port reads the wave's table from the user's OS update file. With the file named, `main` is better than 2026-12-24: `Dance Lead` 9.3 dB, `Super Org Punch` 11.6 dB (17.9 before). Without it, which is how the census runs, both are worse. `5th Poly Arp` moves 1.6 dB either way. `Shoreline Whl` has the same dry colour on both builds, so its change is on the wet or LLE side. `Calling Whl`, `Big Felt Pad Whl` and `Rehearsal Pipes` also changed native level and were not traced further.

No port bug was found and no constant was changed.

### 5.3 Each closing switch over every program that uses it

One switch at a time against the like-for-like run, with the OS update file named (`tools/lle_census_variants.py --wave-tables`). "Closer" and "further" count programs whose summed excess over the four limits moves by more than 0.1. "Excess" is the net excess removed, in limit units. Data: [census-2026-12-27-switches.csv](data/census-2026-12-27-switches.csv).

| Switch | Moved | Closer | Further | Excess | State |
|---|---:|---:|---:|---:|---|
| Synth set of 6 | 197 | 122 | 29 | 203.5 | four of them default since D1595 |
| `--synth-fw-cutoff` | 170 | 86 | 26 | 78.7 | opt-in |
| OS update file alone | 135 | 78 | 28 | 64.1 | needs the user's file |
| `--synth-stage3` | 35 | 24 | 2 | 54.1 | default since D1595 |
| `--synth-fw-fm` | 22 | 19 | 0 | 43.8 | default since D1595 |
| `--synth-p oracle` | 64 | 44 | 13 | 39.0 | diagnostic, not a flip candidate |
| `--legacy-organ-level`, pipe velocity, chain swell | 31 | 25 | 5 | 20.8 | opt-out of D1486 |
| `--organ-level firmware` | 31 | 23 | 8 | 18.3 | opt-in |
| `--synth-lfo-unipolar` | 20 | 10 | 6 | 18.2 | default since D1595 |
| `--b3-processor on --b3-scanner on` | 19 | 14 | 5 | 16.8 | opt-in |
| `--synth-filter-drive` | 79 | 32 | 26 | 10.4 | default since D1595 |
| `--firmware-piano-shaped-release` | 33 | 6 | 1 | 10.0 | opt-in |
| `--fx-synth-cab` | 7 | 6 | 1 | 6.2 | opt-in |
| `--fx-delay-fb-flam` | 6 | 3 | 2 | 1.9 | default since D1993 |
| `--synth-unison-sync` | 0 | 0 | 0 | 0 | opt-in |
| `--synth-p verified` | 99 | 28 | 42 | -0.9 | diagnostic |
| `--legacy-piano-fx1` | 81 | 9 | 63 | -97.6 | opt-out of D1486: the default is right |

Closing a census gap is not hardware evidence.

### 5.4 Causes of the large gaps (72 programs, like-for-like)

A switch "closes" a gap when the score ends under 3 and improves by at least 1. Each program is counted once: the OS update file alone first, then the single switch with the lowest score, then the set of 6, then the P tables. All are in [census-2026-12-27-gaps.csv](data/census-2026-12-27-gaps.csv).

| Cause | Programs |
|---|---:|
| A ported switch closes it | 49 |
| P table rows (diagnostic) | 5 |
| Unknown | 18 |

| Closing switch (counted once) | Programs |
|---|---:|
| `--synth-fw-cutoff` | 11 |
| `--synth-fw-fm` | 9 |
| OS update file (NS4_WAVE_TABLES) alone | 8 |
| `--synth-stage3` | 6 |
| `--synth-filter-drive` | 3 |
| synth set of 6 | 3 |
| `--fx-synth-cab` | 2 |
| `--legacy-organ-level (and pipe velocity, chain swell)` | 2 |
| `--b3-processor on --b3-scanner on` | 2 |
| `--firmware-piano-shaped-release` | 1 |
| `--synth-lfo-unipolar` | 1 |
| `--legacy-piano-fx1` | 1 |

The 18 unknown, split by whether the gap is already there with every effect off:

- **Source side** (dry colour in dB): Dramatic Opening (D) 24, TapePiano AT (C) 31, Unclocked Pad (F) 18, Silent Upright (F) 9, Boxxx (A) 8, Favorite Video (B) 22, EP Steps (F) 20, Gray Pad Whl (C) 17, Steam Piano (E) 20, Helium Whl (E) 7, Rose Synth Piano (D) 12, PineScape Synth (E) 8, Solo n Walk B3 (B) 13.
- **Effects side** (dry colour under 5 dB): Amped Phase Clav (D), Clean Marimba AT (F), PWM Pan Pad (B), Wah EP Ondre J (E), Bubbles Mk I (A).

This narrows each one to a half of the chain; none is traced to a firmware path. Dramatic Opening and TapePiano AT drop to about 3 and 4.3 with their best switch.

### 5.5 Worst 25

Level, colour, tail and width are native minus LLE in dB with effects on.

| Rank | Program (bank) | Engines | Score | Level | Colour | Tail | Width | Cause |
|---|---|---|---:|---:|---:|---:|---:|---|
| 1 | Glow Chords Whl (D) | synth | 11.0 | -33.0 | 20.9 | +3.8 | +4.1 | `--synth-stage3` (to 1.9) |
| 2 | Dramatic Opening (D) | synth | 9.3 | -27.8 | 25.0 | +3.9 | -0.3 | unknown |
| 3 | Synth Clarinet (F) | synth | 9.0 | +5.4 | 35.9 | +1.3 | +9.4 | `--synth-fw-fm` (to 0.9) |
| 4 | TapePiano AT (C) | piano+synth | 8.0 | -20.2 | 32.0 | +6.0 | +0.0 | unknown |
| 5 | Short Chords (E) | synth | 6.8 | -20.3 | 7.9 | +5.0 | +15.6 | `--synth-fw-cutoff` (to 1.2) |
| 6 | Clav LFO Wah Whl (B) | piano | 6.8 | -2.6 | 9.9 | +67.6 | +0.7 | `--firmware-piano-shaped-release` (to 2.5) |
| 7 | Danceflr Peak MW (D) | synth | 6.5 | -19.4 | 2.3 | +3.6 | -21.2 | `--synth-stage3` (to 0.9) |
| 8 | Unclocked Pad (F) | synth+sample | 6.1 | +18.3 | 17.3 | +1.1 | -4.4 | unknown |
| 9 | ZigZag Arp J3 (F) | synth | 6.1 | -18.3 | 6.1 | -10.7 | +1.1 | `--synth-filter-drive` (to 1.4) |
| 10 | Super Org Punch (D) | synth | 5.8 | -2.5 | 23.4 | +0.0 | +3.3 | OS update file (NS4_WAVE_TABLES) alone (to 2.9) |
| 11 | Flammable AT (E) | synth | 5.8 | +4.4 | 23.2 | -0.5 | -9.2 | `--synth-filter-drive` (to 2.2) |
| 12 | Time Warp Saw (F) | synth | 5.6 | -16.9 | 18.9 | +12.9 | -0.1 | synth set of 6 (to 2.4) |
| 13 | Tines Layer (A) | piano+synth | 5.5 | +5.4 | 21.9 | +4.5 | -3.9 | `--synth-fw-fm` (to 0.5) |
| 14 | ScissorSplit Whl (F) | synth | 5.1 | -15.4 | 10.9 | +6.6 | -27.4 | `--synth-fw-cutoff` (to 1.1) |
| 15 | Church Layer 1 (E) | organ+piano+synth | 5.1 | -15.3 | 9.9 | +3.5 | +4.6 | `--synth-stage3` (to 1.6) |
| 16 | Silent Upright (F) | piano+synth | 5.1 | +15.2 | 6.2 | -1.2 | +0.0 | unknown |
| 17 | J3 Soul Lead (E) | synth | 5.0 | -15.1 | 7.0 | +1.9 | +0.9 | `--fx-synth-cab` (to 2.9) |
| 18 | Shoreline Whl (A) | piano+synth | 5.0 | +1.6 | 19.9 | -2.0 | -16.6 | `--synth-fw-cutoff` (to 2.3) |
| 19 | Coral Whl (B) | synth | 5.0 | +0.8 | 19.9 | +1.7 | -2.2 | `--synth-fw-fm` (to 1.0) |
| 20 | Dance Lead (C) | synth | 5.0 | +1.6 | 19.9 | +0.6 | -19.2 | OS update file (NS4_WAVE_TABLES) alone (to 2.6) |
| 21 | Digi Keys Pad (A) | piano+synth | 5.0 | +3.1 | 19.8 | -1.8 | +4.9 | `--synth-fw-fm` (to 2.0) |
| 22 | Crackle n Pd Whl (C) | piano+synth | 4.9 | +14.7 | 7.4 | -13.3 | -5.0 | P table rows: `--synth-p oracle` (to 2.3) |
| 23 | Boxxx (A) | piano+synth | 4.8 | +5.1 | 6.6 | -48.4 | +0.1 | unknown |
| 24 | Dreamy Syn Tines (F) | synth | 4.6 | +5.5 | 18.4 | +0.2 | -5.9 | OS update file (NS4_WAVE_TABLES) alone (to 1.1) |
| 25 | Sine Saw Plk Whl (A) | synth | 4.4 | -2.8 | 17.7 | +2.4 | -1.0 | `--synth-filter-drive` (to 0.3) |

### 5.6 Not scored: oracle silent

The main run has 5 programs with a silent LLE render and 5 silent on both sides; the like-for-like run 3 and 5. The causes were not traced again. On 2026-12-26 they were: no To Rotary in the post-stage run (Rotor Clav, Rotor EP), the PRU delay path being off (J3 Super Sawz) and the full-wet delay of two pianos in the bus tap configuration ([lle-fx-defaults](lle-fx-defaults.md) s3).

## 6. Census rerun of 2026-12-27 on `df9a4ac2`

Section 5 predates D1595 and D1768 (the LLE piano through the post stage, so one run replaces the "like-for-like" and "main" pair). Same tools, note and score as section 5; per program [census-2026-12-27b.csv](data/census-2026-12-27b.csv). Oracle: `lle_engine_run` defaults (`NS4_LLE_FX_FW_RATE`, `FX_FIR`, `PRU_DELAY`, `IIR_ACCEL`, `TO_ROTARY`), `NS4_LLE_OUTPUT_AA` unset.

| | 12-27 main (5.1) | 12-27 like-for-like (5.1) | `df9a4ac2` |
|---|---:|---:|---:|
| Scored | 374 | 376 | 384 |
| Inside the threshold (score 1 or under) | 114 | 89 | 107 |
| 1 to 3 | 191 | 215 | 240 |
| 3 to 6 | 60 | 63 | 33 |
| 6 or more | 9 | 9 | 4 |
| Median score | 1.57 | 1.65 | 1.33 |
| Level over 3 dB (effects on) | 176 | 191 | 165 |
| Colour over 4 dB | 194 | 215 | 149 |
| Tail over 10 dB | 16 | 18 | 86 |
| Width over 10 dB | 44 | 46 | 29 |

The columns are not one to one: the piano oracle and the native core both changed.

**Tail regression (not traced, bean `ns4-tlrg`).** Tail over 10 dB grew from 16 to 86 programs, and from 34 to 129 with effects off. It is on the native side: over the 70 programs scored in both runs that are newly over 10 dB, the median native tail column moves from 1.15 to -10.1 dB while the oracle's moves from 0.95 to 1.9 dB; 68 of the 70 have a piano. D1760 (piano key-up level opt-in again) is a candidate and is not tested. D1912 changed the piano key-up after `df9a4ac2`.

### 6.1 The 37 large gaps

One of the 37 closes with `NS4_LLE_OUTPUT_AA=1` ([lle-output-alias](lle-output-alias.md)): `Favorite Video` (B), 3.60 to 2.48. All 37 were rendered again with it ([census-2026-12-27b-aa.csv](data/census-2026-12-27b-aa.csv), scored against the level medians of the full run; no other score moves by 0.05). Every opt-in switch was then rendered over the other 36 (`tools/lle_census_variants.py`, restricted to them, with the OS update file): [census-2026-12-27b-switches.csv](data/census-2026-12-27b-switches.csv). Closing a census gap is not hardware evidence. Per program causes belong to bean `ns4-g18t`.

## Implications

- The audio is not done: on `df9a4ac2` 107 of 384 comparisons are inside the threshold and 37 are large gaps (section 6).
- Most large gaps close with something already ported. `--synth-fw-cutoff` was the largest one still opt-in in section 5.3.
- The organ level of D1486 moves away from the LLE. It was set from the firmware and checked against clips, so it needs a hardware recording at a known fader, not a constant fitted to the census.

## Follow-ups

1. Sort the 36 gaps of section 6.1 by cause (bean `ns4-g18t`).
2. Trace the tail regression of section 6 (piano-only programs first).
3. Decide the switches of section 5.3 that move more programs closer than further: each needs its provenance checked against the firmware first.
4. Keep this table current in the same PR that changes an item.
