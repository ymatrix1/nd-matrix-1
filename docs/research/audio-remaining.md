# Audio parity: what is still open (consolidated list)

- **Checked:** 2026-12-25
- **Sources:** `main` at `65cecb62` (merged PRs past #1569) and the open PRs named below; code under `crates/`; `.beans/`; [data/census-2026-12-24.csv](data/census-2026-12-24.csv) (run at `d89ca1f5`, before some later merges), [synth-census-1224-causes](synth-census-1224-causes.md), [census-worst-programs-1224](census-worst-programs-1224.md), [feature-gap-census](feature-gap-census.md), [synth-unison-width](synth-unison-width.md). Nothing was built or rendered for this pass.
- **Question:** what is still left to port, and what is wrong or missing in the LLE?

**Cat:** **a** not ported, **b** ported but opt-in, **c** LLE / oracle fault, **d** real-time cost, **e** needs a hardware recording, **f** needs the owner.

All dB figures are native against the LLE, not against hardware, unless said otherwise. Program counts are of the 384 factory programs and count programs that use a feature, not programs where it is audible. Old row numbers are kept (`#`) because other notes cite them.

## 1. Open items, ranked by audible gain and programs affected

| Rank | # | Item | Cat | Programs, size | What is open |
|---|---|---|---|---|---|
| 1 | 10, 13, 18, 22 | Synth switch set: `--synth-fw-fm`, `--synth-unison-sync`, `--synth-filter-drive`, `--synth-fw-cutoff`, `--synth-lfo-unipolar`, `--synth-stage3` (LP+HP) | b, f, e | 115 synth-only: 69 closer, 10 further; median colour 5.9 to 3.6 dB, level 3.9 to 2.7. LP+HP 40, FM 25 (up to about 30 dB per program) | Explain the regressions (draft #1567: default oscillator level rows up to 12 dB high; cutoff switch and the four PR 1558 programs: [synth-fw-cutoff-clips](synth-fw-cutoff-clips.md)), then flip |
| 2 | 3, 25 | Piano and organ level as the firmware sets them | b, f, e | 185 change; piano and B3 about 7 dB quieter; piano median +7.9 to +0.8 dB. Organ moves further from the hardware clips | Draft #1486. Farfisa +7 to +10 dB (not ported); clips at a known fader |
| 3 | SUPER | Synth Unison width: `--synth-stage-unison`, `--synth-unison-sync`, `--synth-fw-fm`; SUPER 2..4 wavetables | b | 95 ignore Unison on stage waves; 66 over 10 dB in width; probe median 17 to 0.4 dB | #1452 covers SUPER 2..4 (section 4); factory census with the three switches and CPU cost not run; layer start phases of stacked saws untraced |
| 4 | 12, 26 | Piano release, key-up, Soft Release, Dyn Comp, Unison, String Res | b, a, c, e | 272 piano; 45 of 79 piano-only over 10 dB in tail; String Res 223; Dyn Comp 71 | Key-up level and Dyn Comp law are default ([piano-release-flips](piano-release-flips.md); 5 effect programs clamp a few samples). Release time, shaped release, Soft Release and Unison stay opt-in (not validated); resonance voices opt-in (A/B open) |
| 5 | 2 | Sample pitch, zone and loop: `--sample-pitch fw`, `--sample-loop-fw` | b, f | 119; wrong zone on about 26 % of voices by default; level median 0.09 dB | Flips; loop decode after the first block; release check in #1445 |
| 6 | 9 | B3 processor, scanner, Leslie | b, d, e | B3 24: level -3.7 to -1.4 dB median, colour 7.4 to 4.6 dB with processor and scanner | Flips; firmware Leslie over the 0.8 ms block; hand written equations for the generated Leslie files; single-note and percussion recordings; percussion step 12 to 14 dB over the LLE |
| 7 | 7 | Reverb | b, e, f | 325 under the SHARC bounds rule, size not measured | `--fx-reverb-sharc-bounds` (D1243) undecided; tail and wet level need hardware. Firmware reverb, ring words and Spring colour are default |
| 8 | 6 | Mod 2 words and rate | b | 158; corner frequencies 1.106x high at 48 kHz | Draft #1467 flips the two Mod 2 switches and the vibrato law; `--chorus-ext40` costs CPU |
| 9 | 8, 19 | Sustain hold and re-strike, arpeggiator step law | b, f, e | CC64: 288 synth; arp about 21 (timing correlation 0.38 to 0.72) | Pedal switches checked against ARM and LLE, both stay opt-in: re-strike needs the 48 voice pool; hold has untested corners ([synth-sustped](synth-sustped.md) s6). `--synth-arp-step-law` (#1568); release and gate recordings. The sustain pedal itself is default |
| 10 | 17, 20 | PUMP restart, wavetable bank | b, f | 2; 12 (without the OS file) | FX defaults are all default (D308, D410); the compressor position is the firmware's (D1288) and its call rate is default (D1588). D127 is `proposed` |
| 11 | 16, 27 | Real time: B3 Bass and Farfisa stages; LLE as a live engine | d, f | 6; LLE NO-GO | Fast Bass at 0.81 ms paced is accepted (D1489, owner 2026-12-25: no new thread, no added latency). Exact Bass and one core still over; Phase 8 gates |
| 12 | 4, 5, 11 | Aux KB / Extern velocity curves; mouse velocity | b, e, f | no factory size | `--firmware-velocity-curves`; D084 is `proposed` |

Also open, not sized: voice pool and steal order (`--synth-fw-voice-pool`, #1541); program LFO on the Master Clock (#1558, 7 programs); HighPass / BandPass Drive 2nd harmonic (LLE has 16 to 23 dB more, [synth-filter-drive](synth-filter-drive.md)); Twin / JC / Small cabinet voicings (`ns4-4p0s`, e); delay feedback effects (`ENS`, `VIBE`, `CHOR`, `SPACE` default since D1592, `FLAM` opt-in until OQ92; a hardware note would confirm that the dry note is processed, and the delay's feedback all-pass words per type are not ported, a, e); quiet native programs on arp holds (`ns4-vxq7`).

Not ported outside the audio engine: host parameters for synth, organ and piano (`ns4-4w9l`, `ns4-h7he`), Clav rocker in the Modern UI (`ns4-r0ck`), MIDI and menu gaps (`ns4-m1dv`).

## 2. LLE and oracle faults (they limit every comparison above)

| Fault | Effect | State |
|---|---|---|
| Piano tap is a unity stand-in before the SMP post stage | Piano release, Wah, comp and amp cannot be judged; four SMP gate words never re-open | `ns4-fsp1`, `ns4-d83b` |
| FX cores run at half the firmware rate by default | FX comparisons skewed | `NS4_LLE_FX_FW_RATE=1` (D1520); some programs get worse |
| Synth Amp Sim images; full-wet delay gives no echo | Wrong synth FX outliers | #1566 (draft, opt-in) fixes the Amp images; PRU0 is not emulated (`ns4-orcl`) |
| 9 to 18 kHz on the firmware routing: native synth 26 dB, sample 22 dB under | Unattributed | [native-vs-lle-full-sound](native-vs-lle-full-sound.md) |
| One stand-in sample serves all sample layers | Sample rows unreliable | `ns4-jejc` |
| Golden run drops a held sustain pedal near tick 20,190; the synth tap never releases | Pedal and release checks need care | [synth-sustped](synth-sustped.md) s6 |
| Vox silent at the host without the opt-in FX route | Organ rows need the opt-in (`--fx-routing firmware`; `NS4_LLE_FW_ROUTING=1` in `lle_golden`) | `ns4-xic0`, [lle-piano-to-rotary](lle-piano-to-rotary.md) s3 |
| Piano and synth in one LLE run (SMP ring stays 0) | Mixed programs not comparable | `ns4-87q2` |
| Piano To Rotary silent without `NS4_LLE_TO_ROTARY=1` | Rotor Clav, Rotor EP need the opt-in; the bus is not in the firmware routing | [lle-piano-to-rotary](lle-piano-to-rotary.md) |
| SMP ring: 2 of 4 units a pass at the default FX rate (all at `NS4_LLE_FX_FW_RATE=1`; the SY ring drops nothing since D1213); host scale unknown; the three-zone program's 1.7 semitones are most likely a 48 kHz read of a 43,402 Hz WAV | Levels are relative only | OQ89, OQ98, `ns4-7d2q` |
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

## Implications

- The audio is not done. The census at `d89ca1f5` has 373 comparisons, median score 1.88 (1 = one limit) and 51 programs at 1 or under. With effects on: level over 3 dB on 177, colour over 4 dB on 243.
- Most of the known gain is already ported and opt-in. The next step is explaining the regressions and deciding flips, not porting.

## Follow-ups

1. Re-run the census on current `main` with `NS4_LLE_FX_FW_RATE=1` and, after #1566, `NS4_LLE_FX_FIR=1`, then re-rank.
2. Keep this table current in the same PR that changes an item.
