# Audio parity: what is still open (consolidated list)

- **Checked:** 2026-12-26 (section 5 and the rows that cite it; the rest 2026-12-25)
- **Sources:** [data/census-2026-12-26.csv](data/census-2026-12-26.csv), [data/census-2026-12-26-gaps.csv](data/census-2026-12-26-gaps.csv) (section 5); `main` at `65cecb62` (merged PRs past #1569) and the open PRs named below; code under `crates/`; `.beans/`; [data/census-2026-12-24.csv](data/census-2026-12-24.csv) (run at `d89ca1f5`, before some later merges), [synth-census-1224-causes](synth-census-1224-causes.md), [census-worst-programs-1224](census-worst-programs-1224.md), [feature-gap-census](feature-gap-census.md), [synth-unison-width](synth-unison-width.md). Nothing was built or rendered for this pass.
- **Question:** what is still left to port, and what is wrong or missing in the LLE?

**Cat:** **a** not ported, **b** ported but opt-in, **c** LLE / oracle fault, **d** real-time cost, **e** needs a hardware recording, **f** needs the owner.

All dB figures are native against the LLE, not against hardware, unless said otherwise. Program counts are of the 384 factory programs and count programs that use a feature, not programs where it is audible. Old row numbers are kept (`#`) because other notes cite them.

## 1. Open items, ranked by audible gain and programs affected

| Rank | # | Item | Cat | Programs, size | What is open |
|---|---|---|---|---|---|
| 1 | 10, 13, 18, 22 | Synth switch set: `--synth-fw-fm`, `--synth-unison-sync`, `--synth-filter-drive`, `--synth-fw-cutoff`, `--synth-lfo-unipolar`, `--synth-stage3` (LP+HP) | b, f, e | 115 synth-only: 69 closer, 10 further; median colour 5.9 to 3.6 dB, level 3.9 to 2.7. LP+HP 40, FM 25 (up to about 30 dB per program) | Explain the regressions (#1567: default oscillator level rows up to 12 dB high; cutoff switch and the four PR 1558 programs: [synth-fw-cutoff-clips](synth-fw-cutoff-clips.md)), then flip |
| 2 | 3, 25 | Piano and organ level as the firmware sets them | b, f, e | 185 change; piano and B3 about 7 dB quieter; piano median +7.9 to +0.8 dB. Organ moves further from the hardware clips | Default since D1486 (#1486 merged). Against the 2026-12-26 census the organ-level opt-outs close B3 gaps (section 5). Farfisa +7 to +10 dB (not ported); clips at a known fader |
| 3 | SUPER | Synth Unison width: `--synth-stage-unison`, `--synth-unison-sync`, `--synth-fw-fm`; SUPER 2..4 wavetables | b | 95 ignore Unison on stage waves; 66 over 10 dB in width; probe median 17 to 0.4 dB | #1452 covers SUPER 2..4 (section 4); factory census with the three switches and CPU cost not run; layer start phases of stacked saws untraced |
| 4 | 12, 26 | Piano release, key-up, Soft Release, Dyn Comp, Unison, String Res | b, a, c, e | 272 piano; 45 of 79 piano-only over 10 dB in tail; String Res 223; Dyn Comp 71 | Dyn Comp law is default; the key-up level is opt-in again since D1760 ([piano-keyup-release-swell](piano-keyup-release-swell.md), [piano-release-flips](piano-release-flips.md); 5 effect programs clamp a few samples). Release time, shaped release, Soft Release and Unison stay opt-in (not validated); resonance voices opt-in (A/B open); 2026-12-26: the shaped release takes Clav LFO Wah 6.8 to 0.4 and Amped Phase Clav 3.8 to 0.8 |
| 5 | 2 | Sample pitch, zone and loop: `--sample-pitch fw`, `--sample-loop-fw` | b, f | 119; wrong zone on about 26 % of voices by default; level median 0.09 dB | Flips. Loop decay and seam (#1556) and the release check (#1445) are merged |
| 6 | 9 | B3 processor, scanner, Leslie | b, d, e | B3 24: level -3.7 to -1.4 dB median, colour 7.4 to 4.6 dB with processor and scanner | Flips; firmware Leslie over the 0.8 ms block; hand written equations for the generated Leslie files; single-note and percussion recordings; percussion step 12 to 14 dB over the LLE |
| 7 | 7 | Reverb | b, e, f | 325 under the SHARC bounds rule, size not measured | `--fx-reverb-sharc-bounds` (D1243) undecided; tail and wet level need hardware. Firmware reverb, ring words and Spring colour are default |
| 8 | 6 | Mod 2 words and rate | b | 158; corner frequencies 1.106x high at 48 kHz | The two Mod 2 switches and the vibrato law are default (D1467); `--chorus-ext40` costs CPU |
| 9 | 8, 19 | Sustain hold and re-strike, arpeggiator step law | b, f, e | CC64: 288 synth; arp about 21 (timing correlation 0.38 to 0.72) | Re-strike and the 48 voice pool are default on all but sample layers (D1599). The hold switch stays opt-in: untested corners ([synth-sustped](synth-sustped.md) s6). `--synth-arp-step-law` (#1568); release and gate recordings. The sustain pedal itself is default |
| 10 | 17, 20 | PUMP restart, wavetable bank | b, f | 2; 12 (without the OS file) | FX defaults are all default (D308, D410); the compressor position is the firmware's (D1288) and its call rate is default (D1588). D127 is `proposed` |
| 11 | 16, 27 | Real time: B3 Bass and Farfisa stages; LLE as a live engine | d, f | 6; LLE NO-GO | Fast Bass at 0.81 ms paced is accepted (D1489, owner 2026-12-25: no new thread, no added latency). Exact Bass and one core still over; Phase 8 gates |
| 12 | 4, 5, 11 | Aux KB / Extern velocity curves; mouse velocity | b, e, f | no factory size | `--firmware-velocity-curves`; D084 is `proposed` |

Also open, not sized: the 56 voice pool of sample layers ([synth-voice-pool](synth-voice-pool.md) s2.2); program LFO on the Master Clock (#1558, 7 programs); HighPass / BandPass Drive 2nd harmonic (LLE has 16 to 23 dB more, [synth-filter-drive](synth-filter-drive.md)); Twin / JC / Small cabinet voicings (`ns4-4p0s`, e); delay feedback effects (`ENS`, `VIBE`, `CHOR`, `SPACE` default since D1592, `FLAM` opt-in until OQ92; a hardware note would confirm that the dry note is processed, and the delay's feedback all-pass words per type are not ported, a, e); quiet native programs on arp holds (`ns4-vxq7`).

Not ported outside the audio engine: host parameters for synth, organ and piano (`ns4-4w9l`, `ns4-h7he`), Clav rocker in the Modern UI (`ns4-r0ck`), MIDI and menu gaps (`ns4-m1dv`).

## 2. LLE and oracle faults (they limit every comparison above)

| Fault | Effect | State |
|---|---|---|
| Piano tap is a unity stand-in before the SMP post stage | Piano release, Wah, comp and amp cannot be judged; four SMP gate words never re-open | `ns4-d83b`; `--smp-gates` / `--piano-post-stage` hold the gates open |
| Native LP24 / HP24 amp on synth units is an octave low (found by the oracle at the firmware FX rate, now its default; `NS4_LLE_FX_FW_RATE=0` opts out) | HP24 / LP24 synth programs read 7 to 10 dB apart | Native port runs the pair at `F`, synth units run at `2F` ([lle-fx-defaults](lle-fx-defaults.md)); not fixed |
| Synth Amp Sim images; full-wet delay gives no echo | Wrong synth FX outliers | the Amp images run by default (`NS4_LLE_FX_FIR=0` opts out, [lle-fx-defaults](lle-fx-defaults.md) s2); the PRU0 delay path runs by default (`NS4_LLE_PRU_DELAY=0` opts out, `ns4-orcl`) and J3 Super Sawz sounds (score 2.4); RoomUpright Whl and DistantGrand (piano) stay silent unless run with `--piano-post-stage` (stand-in, opt-in) |
| 9 to 18 kHz on the firmware routing (was: native synth 26 dB, sample 22 dB under) | Mostly harness, fixed. Saw, pulse and triangle: native takes twice the firmware's increment, opt-in `--synth-osc-stage-rate`. Other waves and the organ not attributed | [synth-osc-stage-rate](synth-osc-stage-rate.md) |
| One stand-in sample serves all sample layers | Sample rows unreliable | `ns4-jejc` |
| The synth tap never releases (it reads ahead of the amp envelope, ASSUMED) | Release checks need the firmware routing. The dropped pedal near tick 20,190 is fixed (startup read of the pedal jack) | [lle-pedal-jack](lle-pedal-jack.md) |
| Vox silent in `lle_golden` without `NS4_LLE_FW_ROUTING=1` (`lle_engine_run` takes the firmware routing by default, `--fx-routing assumed` opts out) | Golden organ rows need the opt-in | `ns4-xic0`, [lle-fx-defaults](lle-fx-defaults.md) s4 |
| Piano and synth in one LLE run needs `--smp-gates` (the ARM settle job closes the post stage gates) | Mixed programs compare only with the stand-in | `ns4-d83b` (the real reopening path) |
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

## 5. Census of 2026-12-26

Native core against the LLE over the 384 factory programs, v1.66, MIDI 60 velocity 100, `tools/lle_full_census.py` and `tools/lle_census_metrics.py`.

| Setting | Value |
|---|---|
| Code | `4a39194d` with PRs #1576 (`6f7abce4`), #1582 (`a51aab6b`) and #1584 (`c96c0331`) merged locally. All three have merged since, with a few later commits, and `main` has moved (`12a81fa5` when this was written; #1594 and D1598 among others change native defaults). Not re-run on it |
| Oracle | `NS4_LLE_FX_FW_RATE=1`, `NS4_LLE_FX_FIR=1`, `NS4_LLE_TO_ROTARY=1`; `NS4_LLE_PRU_DELAY` off |
| Main run | `--piano-post-stage` for piano-only programs (their own level median); mixed programs in the default configuration |
| Like-for-like run | every piano program in the default configuration, as on 2026-12-24 |
| Score | worst of level/3, colour/4, tail/10, width/10 dB after the level offset; 1 or under is inside every limit; "large gap" is 3 or more |

### 5.1 Against the old numbers

| | 2026-12-24 (`d89ca1f5`) | 2026-12-26 main | 2026-12-26 like-for-like |
|---|---|---|---|
| Scored | 373 | 374 | 376 |
| Inside the threshold (score 1 or under) | 51 | **84** | 67 |
| 1 to 3 | 234 | 214 | 231 |
| 3 to 6 | 76 | 67 | 69 |
| 6 or more | 12 | 9 | 9 |
| Median score | 1.88 | 1.62 | 1.75 |
| Level over 3 dB (effects on) | 177 | 180 | 193 |
| Colour over 4 dB | 243 | 199 | 220 |
| Tail over 10 dB | 56 | 49 | 57 |
| Width over 10 dB | 66 | 60 | 61 |
| Oracle silent / both silent | 6 / 5 | 5 / 5 | 3 / 5 |

Of the 373 programs scored in both, the main run has 132 better and 61 worse by more than 0.25. Best: Wooden Queen 7.7 to 1.0, Vintage Strings 5.7 to 1.3, Soul Bass Split 4.8 to 0.7, OD Rock Bass 6.3 to 2.5. Worst: Crackle n Pd Whl 1.6 to 4.8, Unclocked Pad 3.1 to 6.1, Church Layer 1 2.5 to 5.1, EP Steps 1.7 to 4.1, B3 Squabble 2.2 to 4.1. The regressions were not traced to a commit.

The level limit is relative to the median native-minus-LLE gap of the run (10.1 dB; 8.4 dB for piano-only through the post stage). The LLE host scale is unknown. Organ-only programs moved from 12.8 to 6.0 dB over the LLE (native 7.0 dB quieter, LLE unchanged, consistent with D1486), so they now sit below the synth-led median. In absolute terms they are closer to the LLE than synth is. The B3 rows below say that organ and synth are out of balance against the LLE, not which level is right: the hardware clips had the organ 11 dB low (D1486).

### 5.2 Causes of the large gaps (76 programs)

The 76 large programs were re-rendered natively with each opt-in switch against the same LLE renders. A switch "closes" a gap when the score ends under 3 and improves by at least 1. Each program is counted once: the OS update file alone first, then the single switch with the lowest score, then a switch set, then the P tables.

| Cause | Programs |
|---|---|
| Core opt-in closes it | **55** (13 of them end at 1 or under) |
| P table rows (`--synth-p oracle` / `verified`, diagnostic, not a flip candidate) | **7** |
| LLE fault, shown | **0** of the 76 (the oracle-silent programs are in 5.4) |
| Core not ported, shown | **0** |
| Unknown | **14** |

| Closing switch (counted once) | Programs |
|---|---|
| `--synth-fw-cutoff` | 11 |
| `--synth-stage3` | 9 |
| `--synth-fw-fm` | 8 |
| OS update file (`NS4_WAVE_TABLES`) alone | 5 |
| `--organ-level firmware` | 4 |
| `--b3-processor on --b3-scanner on` | 3 |
| Synth set of 6 (row 1), no single switch | 3 |
| `--firmware-piano-shaped-release` | 2 |
| `--fx-synth-cab` | 2 |
| `--fx-delay-fb-*` | 2 |
| `--synth-filter-drive` | 2 |
| `--legacy-piano-fx1` (opt-out of D1486) | 2 |
| `--synth-unison-sync` | 1 |
| `--synth-lfo-unipolar` | 1 |

Counted with overlap: the synth set of 6 closes 40 by itself, `--synth-fw-cutoff` 17, `--synth-stage3` 14, `--synth-fw-fm` 13, the organ opt-outs (`--legacy-organ-level --legacy-pipe-velocity --legacy-b3-chain-swell`) 10.

Limits of this table: it counts the large programs only, so a switch's regressions elsewhere are not in it; the switch runs had `NS4_WAVE_TABLES` set (the main run did not), which alone changes renders; closing a census gap is not hardware evidence.

### 5.3 Worst 25 (main run)

Level, colour, tail and width are native minus LLE in dB with effects on. All 76 and the closing switch of each are in [census-2026-12-26-gaps.csv](data/census-2026-12-26-gaps.csv).

| Rank | Program (bank) | Engines | Score | Level | Colour | Tail | Width | Cause |
|---|---|---|---|---|---|---|---|---|
| 1 | Dramatic Opening (D) | synth | 14.1 | -42.3 | 24.6 | +5.1 | -0.3 | unknown |
| 2 | Glow Chords Whl (D) | synth | 11.0 | -33.0 | 20.9 | +3.8 | +4.1 | `--synth-stage3` (to 1.5) |
| 3 | Synth Clarinet (F) | synth | 9.0 | +5.4 | 35.9 | +1.3 | +9.4 | `--synth-fw-fm` (to 0.9) |
| 4 | TapePiano AT (C) | piano+synth | 8.4 | -25.2 | 31.6 | -5.3 | +0.0 | unknown |
| 5 | Short Chords (E) | synth | 6.8 | -20.3 | 7.9 | +5.0 | +15.6 | synth set of 6 (to 0.6) |
| 6 | Clav LFO Wah Whl (B) | piano | 6.8 | +0.0 | 1.4 | +67.6 | +0.4 | `--firmware-piano-shaped-release` (to 0.3) |
| 7 | Danceflr Peak MW (D) | synth | 6.5 | -19.4 | 2.3 | +3.6 | -21.2 | `--synth-stage3` (to 2.1) |
| 8 | Unclocked Pad (F) | synth+sample | 6.1 | +18.2 | 15.5 | +1.0 | -10.1 | unknown |
| 9 | ZigZag Arp J3 (F) | synth | 6.0 | -18.0 | 5.1 | +5.1 | -3.3 | `--synth-unison-sync` (to 2.4) |
| 10 | Flammable AT (E) | synth | 5.8 | +5.6 | 23.2 | -9.8 | -39.6 | unknown |
| 11 | Time Warp Saw (F) | synth | 5.6 | -16.9 | 18.9 | +12.9 | -0.1 | synth set of 6 (to 2.4) |
| 12 | Super Org Punch (D) | synth | 5.5 | -2.5 | 22.2 | +0.0 | +3.3 | `--synth-stage3` (to 1.1) |
| 13 | Boxxx (A) | piano+synth | 5.5 | +10.3 | 8.2 | -55.3 | -31.0 | unknown |
| 14 | Tines Layer (A) | piano+synth | 5.5 | +5.2 | 21.9 | +4.4 | -3.9 | `--synth-fw-fm` (to 0.4) |
| 15 | ScissorSplit Whl (F) | synth | 5.1 | -15.4 | 10.9 | +6.6 | -27.4 | `--synth-fw-cutoff` (to 2.7) |
| 16 | Church Layer 1 (E) | organ+piano+synth | 5.1 | -15.3 | 9.9 | +3.5 | +4.6 | `--synth-stage3` (to 2.3) |
| 17 | Silent Upright (F) | piano+synth | 5.1 | +15.2 | 6.1 | -0.8 | +0.0 | unknown |
| 18 | Coral Whl (B) | synth | 5.0 | +0.8 | 19.9 | +1.7 | -2.2 | `--synth-fw-fm` (to 0.8) |
| 19 | Digi Keys Pad (A) | piano+synth | 5.0 | +3.1 | 19.8 | -1.8 | +4.9 | `--synth-fw-fm` (to 1.9) |
| 20 | Shoreline Whl (A) | piano+synth | 4.8 | +1.6 | 19.3 | -2.0 | -16.6 | `--synth-fw-cutoff` (to 2.8) |
| 21 | Crackle n Pd Whl (C) | piano+synth | 4.8 | +14.4 | 7.5 | -12.8 | -5.6 | P table rows: `--synth-p oracle` (to 2.1) |
| 22 | J3 Soul Lead (E) | synth | 4.7 | -14.2 | 6.6 | -9.3 | -11.6 | `--fx-synth-cab` (to 2.6) |
| 23 | Dance Lead (C) | synth | 4.7 | +1.6 | 18.8 | +0.6 | -19.2 | `--synth-fw-cutoff` (to 2.8) |
| 24 | Dreamy Syn Tines (F) | synth | 4.6 | +5.5 | 18.4 | +0.2 | -5.9 | OS update file (NS4_WAVE_TABLES) alone (to 1.1) |
| 25 | Wah EP Ondre J (E) | piano | 4.5 | -13.4 | 10.1 | -9.1 | -12.5 | `--legacy-piano-fx1` (to 2.1) |

The 14 unknown: Dramatic Opening (the synth set takes 14.1 to 3.3; free-running arp and LFO start phase suspected, not shown), TapePiano AT (8.4 to 4.2 with the set), Unclocked Pad (6.1 to 3.1), Flammable AT, Boxxx, Silent Upright (gap in the synth source), Favorite Video and PineScape Synth (full-wet delay flag, unchanged with the PRU0 path), EP Steps (dry matches, so effects), Gray Pad Whl, Steam Piano, FM Harpies, PWM Pan Pad, Synth Engine.

### 5.4 Not scored: oracle silent

| Program | Cause |
|---|---|
| Rotor Clav, Rotor EP | LLE configuration: the post-stage run has no To Rotary. In the like-for-like run they score 1.5 and 1.3 |
| J3 Super Sawz | LLE: the PRU0 path was off in this run. It is on by default since D1748 (then 2.4) |
| RoomUpright Whl, DistantGrand | LLE: full-wet delay of a piano; the piano bus tap configuration has no PRU path. With `--piano-post-stage` they score 1.80 and 1.23 ([lle-fx-defaults](lle-fx-defaults.md) s3) |

## Implications

- The audio is not done. The census of 2026-12-26 has 84 of 374 comparisons inside the threshold (was 51 of 373) and 76 large gaps (was 88).
- Most large gaps (55 of 76) close with something already ported. The next step is checking each switch over all the programs it touches and deciding flips, not porting.

## Follow-ups

1. Explain the 14 unknown gaps and the regressions since 2026-12-24 (section 5).
2. Run each closing switch of 5.2 over every program that uses its feature, not only the large ones.
3. Refresh the native side on current `main` (the LLE renders can be reused).
4. Keep this table current in the same PR that changes an item.
