# A split lead and a split pad: two hardware recordings against core and LLE

- **Checked:** 2026-12-26, OS v1.66, `main` at `ce0838d0`
- **Sources (local, never committed):** two program files (`Somebody told Ld.ns4p`, `Ohne dich.ns4p`), one synth preset (`Ohnedich synth.ns4y`) and two 320 kbps mp3 of a real Stage 4 playing the programs, shared on a user forum and supplied by the owner; the factory bank; `ns4 render-patch`; `lle_engine_run`. Derived numbers only. Every decoded field of the three files: [forum-lead-pad-settings.csv](data/forum-lead-pad-settings.csv).
- **Question:** what do the files set, what do they need from the factory bank, and where do the default core and the firmware path (LLE) differ from the hardware?

"A" is `Somebody told Ld` (26 s) and "B" is `Ohne dich` (43 s). All audio figures are **EMPIRICAL**: one recording each, notes estimated from the mp3, velocity 100 assumed, unknown recording gain and chain. No constant was tuned and no default changed.

## 1. Result in short

| # | Finding | Evidence | Class |
|---:|---|---|---|
| 1 | Default core plays A's unison lead almost mono. Hardware and LLE are very wide | s5 | port gap, opt-in `--synth-stage-unison` closes most of it |
| 2 | Default core is 10 to 19 dB darker than A's lead from 4 to 16 kHz, and 7 to 8 dB darker than B's pad from 1.4 to 4 kHz. LLE is much closer | s5, s7 | port gap, traced to the LP12 layer (s6) |
| 3 | Default rotary lacks the 2.5 to 4.5 Hz level modulation of the recording, and is 8 to 23 dB brighter from 5.6 to 11 kHz. LLE organ is within 2.2 dB from 90 Hz to 8 kHz on one stretch | s4 | port gap (firmware Leslie is opt-in) |
| 4 | Core delay echoes are 5 and 9 dB under the LLE | s8 | core against LLE only; recording cannot decide |
| 5 | Core release tail of the lead is about 10 dB above the recording 0.9 s after release | s8 | one tail; cause not found |

## 2. Settings

The CSV has every field. The tables give what sounds. Levels are panel fraction `0..1`; FX amounts are `0..1` except drive and EQ.

### Global

| | A | B |
|---|---|---|
| Split | on, Mid point only, key 65, no crossfade | on, Mid point only, key 60, no crossfade |
| Scene I | organ A (lower), synth A, B, C (upper) | piano A (upper), piano B (lower), synth A (both), synth B (lower) |
| Scene II | organ A (lower) and B (upper) | organ A, synth C (both) |
| Tempo, transpose, global FX | 120 BPM, off, off | 120 BPM, off, off |

Zone ranges were checked by rendering one section at a time at the keys on both sides of the split.

### Organ

| | A | B |
|---|---|---|
| Model, drawbars | B3, `8 8 7 5 6 0 0 2 1` (both layers) | B3, `8 8 8 8 0 6 2 2 3` |
| Level, octave | A 0.77, +2; B 0.76, +1 | 0.24, 0 |
| Percussion, vibrato | off, off | off (soft bit set), off |
| Rotary | on, Slow, drive 6.2 | on, Slow, drive 5.4 |
| Effects | reverb Stage 0.30 | delay 163 ms mix 0.53 feedback 0; reverb Hall Dark 0.69 (type bits in the CSV) |

### Piano

| | A | B layer A | B layer B |
|---|---|---|---|
| Sound | not used (section off) | Digital model 1 | Digital model 2 |
| Level, octave | | 0.26, -1 | 0.43, 0 |
| Timbre, touch, unison, dyn comp | | Soft, Heavy, 2, 1 | Soft, Medium, 0, 0 |
| String res, soft release, pedal noise | | off, on, on | on, off, on |
| Amp / EQ | | LP24; treble +3.5, bass +5.5; drive 0.5 | LP24; treble -6, mid +2, bass +6.25 |
| Delay, reverb | | 163 ms mix 0.53, 1 repeat; on 0.46 | off; on 0.46 |

### Synth, A (all three layers: octave -2, Legato, pitch stick, SUSTPED, no arp)

| | layer A | layer B | layer C |
|---|---|---|---|
| Wave | Multi, Saw 8ve 8ve+ | Shape, Square | Super, Saw |
| Level, Osc Ctrl (0..10), unison | 0.35, 3.9, 3 | 0.35, 5.3, 2 | 0.78, 4.3, 3 |
| Filter | LP24 5.9 kHz, res 0.65, drive 0 | LP24 3.1 kHz, res 0.54, drive 1.0, KBT 2 | LP12 784 Hz, res 0.65, drive 0 |
| Filter env | amount 0.46, A/D/R 3.5 / 3860 / 851 ms, velocity on | amount 0 | amount 0.22, 1.8 / 3860 / 288 ms |
| Amp A/D/R | 0.5 / hold / 41 ms | 0.5 / hold / 4.6 ms | 0.6 / hold / 68 ms |
| Osc env | to pitch -0.62, decay 75 ms, velocity on | to Osc Ctrl -0.22, 1.05 s | 0 |
| LFO | triangle 523 Hz to pitch 0.13 | triangle 242 Hz to Osc Ctrl 0.32 | off |
| Glide | 1.7 | 1.7 | 2.3 |
| Morph | none | wheel: cutoff +0.14 | none |
| Mod 2 | Phaser I, rate 0.43, amount 0.81 | Phaser I, 0.49, 0.80 | Phaser I, 0.39, 0.80 |
| EQ treble / mid / bass dB, mid index | -3.5 / -15 / +9, 18 | -15 / +15 / +6.5, 57 | 0 / -4.25 / 0, 26 |
| Drive, compressor | 2.4, on at 0 | 5.0, on at 0 | 5.3, on at 0 |
| Delay | 20 ms, mix 0.48, fb 0.31, HP, CHOR | 20 ms, 0.20, 0.35, analog, ping-pong, LP, CHOR | 366 ms, 0.24, 0.14, HP, ENS |
| Reverb (Stage) | Bright 0.37 | 0.31 | Bright 0.48 |

The posted description names a flanger. The file stores Phaser on every layer; the flange-like part is the 20 ms delay with `CHOR` in its feedback (ASSUMED reading).

### Synth, B

| | layer A (both zones, scene I) | layer B (lower, scene I) | layer C (scene II) |
|---|---|---|---|
| Source | Multi Saw 8ve, unison 3 | sample (choir), unison 3 | Super Saw, unison 3 |
| Level, pan, octave | 0.65, 0.18, -1 | 0.73, 0, 0 | 0.51, 0, 0 |
| Filter | LP24 622 Hz, res 0.57, KBT 3 | LM 14 kHz, res 0.08, drive 1.0 | LP12 6.6 kHz, res 0.91, KBT 2 |
| Filter env | 0.02 | 0.77, 0.5 / 1820 / 3 ms | 0.45, 0.5 / 5810 / 1490 ms, velocity on |
| Amp A/D/R | 0.5 / 1820 / 110 ms | 0.5 / 3420 / 505 ms | 14 / 2850 / 1490 ms |
| LFO | triangle 0.28 Hz to filter 0.11 | off | triangle 0.12 Hz to Osc Ctrl 0.12 |
| Delay | 156 ms, mix 0.49, fb 0 | 163 ms, 0.53, 0 | 163 ms, 0.53, 0 |
| Reverb | Hall Bright 0.47 | Cathedral Bright 0.50 | off |

`LM` is the panel name of raw filter type 2 (the CSV and `inspect` print `Ladder24`). The `.ns4y` preset's layer C equals program layer A (same wave, filter, envelopes, delay and reverb); the preset also has wheel morphs (level, resonance, LFO amount, and cutoff on its disabled layer A) that the program file does not. B's program file has no morph at all, although the description mentions morphs: the file may not be the exact state played.

### Sounds needed

| File | Needs | In the factory bank (v1.66) |
|---|---|---|
| A | nothing: analog synth and B3. Its stored piano hashes are not used | n/a |
| B | `DX RubbaTines Lrg 6.0.npno`, `DigiGrand 1 Sml 6.0.npno`, `Small Choir Fem ah Soft_CL 4.1.nsmp4` | all three found by `render-patch --backup` |
| preset | stored sample ids belong to analog layers | n/a |

## 3. Notes and controller moves (from the mp3)

Notes were fitted as non-negative sums of one core render per key, then checked in a log-frequency spectrogram. Performance note lists are not tracked.

| Recording | What is heard | Confidence |
|---|---|---|
| A, 0.3 to 6.4 s and 14.4 to 22.3 s | organ alone: scene I lower-zone notes, then scene II chords over both zones | high; LLE peaks fall on the same partials |
| A, 6.5 to 13.3 s | organ held below, monophonic lead above | organ high, lead low |
| A, 22.4 to 24.3 s | lead alone, legato with glides, then release | high for the long notes |
| B, 21.3 to 34.6 s | scene II: five chords of about 2.67 s | medium |
| B, rest | scene I, several layers | not transcribed |

Controller moves, A:

- **Rotor Slow to Fast and back, three times:** about 4.2 to 6.2 s, 10.2 to 11.8 s and 18.2 to 20.4 s. In those windows 60 to 92 % of the level-modulation power (900 to 3500 Hz) is at 4.5 to 8 Hz, against mostly under 35 % elsewhere. A core render with CC 108 = 127 reads 63 to 85 %.
- **Scene II** at about 13.8 s and back at about 22.35 s.

B: scene II from about 21.3 to 34.65 s. Percussive low hits with a falling pitch run through the whole file, also where the choir layer is off, so they are probably a backing track (ASSUMED). They spoil any figure below 300 Hz and add transients above it.

A's three synth layers store Legato without Mono. Core plays them monophonic, as the ARM does ([synth-voice-mode](synth-voice-mode.md)), and the recording agrees: one note at a time, gliding.

## 4. A, organ alone

Band energy in dB against the total (Welch, 8192 samples at 48 kHz, mid channel). A column is named by the lower edge of its band in Hz. `S-M` is side over mid.

| Stretch | Source | 90 | 180 | 355 | 710 | 1.4k | 2.8k | 4k | 5.6k | 8..11k | S-M | S-M 0.7..1.4k / 1.4..2.8k |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| scene I | recording | -9.4 | -2.1 | -8.7 | -9.8 | -15.5 | -26.4 | -43.8 | -57.5 | -69.2 | -3.8 | +2.8 / +5.6 |
| | core default | -9.6 | -2.7 | -5.4 | -13.3 | -17.0 | -31.6 | -43.0 | -45.9 | -48.4 | -8.1 | -1.6 / -1.9 |
| | LLE | -7.8 | -1.8 | -10.9 | -11.8 | -16.6 | -26.3 | -42.6 | -56.0 | -78.7 | -8.5 | -1.1 / +2.3 |
| scene II | recording | -44.8 | -5.9 | -4.5 | -4.7 | -13.3 | -24.7 | -42.3 | -56.0 | -71.6 | -1.3 | +1.3 / +5.4 |
| | core default | -41.6 | -5.5 | -2.4 | -9.3 | -16.5 | -31.4 | -43.4 | -48.2 | -48.8 | -5.6 | +0.2 / +0.8 |
| | LLE | -40.9 | -4.3 | -4.6 | -6.3 | -13.5 | -23.7 | -38.5 | -50.8 | -72.6 | -4.6 | -0.7 / +2.9 |

Share of the level-modulation power of 900 to 3500 Hz at 2.5 to 4.5 Hz (rotor Slow):

| Window | recording | core default | `--rotary-cabinet on` | `--leslie firmware` | LLE |
|---|---:|---:|---:|---:|---:|
| 0.6 to 4.0 s | 0.29 | 0.07 | 0.07 | 0.16 | 0.34 |
| 14.6 to 16.0 s | 0.50 | 0.04 | 0.08 | 0.77 | 0.26 |
| 20.6 to 22.2 s | 0.48 | 0.12 | 0.13 | 0.20 | not rendered |

- This is a second hardware Leslie clip; [leslie-default-flip-evidence](leslie-default-flip-evidence.md) had one. It supports the firmware path on spectrum and modulation. It does not lift that note's CPU blocker.
- Above 8 kHz the LLE falls under the recording; mp3 noise is a possible floor (not separated).
- `--leslie firmware` has no clear band advantage here (0.7 to 2.8 kHz reads 3 to 6 dB above the recording on the first stretch).
- **Split balance** (lead against organ-only level): recording -1.8 dB, core -2.3 dB, LLE -3.5 dB. The swell pedal position is unknown.

## 5. A, the lead

Four stretches pooled (lead alone, three notes, delay and reverb on).

| Source | 355 | 710 | 1.4k | 2.8k | 4k | 5.6k | 8k | 11..16k | S-M |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| recording | -4.8 | -3.9 | -13.5 | -18.6 | -14.2 | -13.6 | -17.0 | -21.3 | -0.6 |
| core default | -4.8 | -6.1 | -10.8 | -19.0 | -24.7 | -29.0 | -34.9 | -39.9 | -13.0 |
| core `--synth-fw-cutoff --synth-filter-drive --synth-stage-unison` | -7.2 | -5.8 | -8.0 | -11.9 | -21.1 | -23.7 | -26.1 | -34.5 | -2.8 |
| LLE | -5.7 | -8.1 | -16.1 | -20.0 | -20.5 | -21.5 | -24.9 | -29.0 | -3.3 |

- `--synth-stage-unison` gives the width. The default, `--synth-fw-cutoff` alone and `--firmware-all` stay near -13 dB.
- `--firmware-all` renders these stretches like the default: it does not include the synth switches.
- The LLE is still 6 to 8 dB under the recording from 4 to 16 kHz.
- **Envelopes:** amp is instant attack and hold with a short release, so the lead's envelope is not a test. **Compressor:** stored amount 0; switching it off changes nothing in core or LLE. **Drive and EQ:** the Amp / EQ block raises 4 to 8 kHz by 3 to 8 dB in core and LLE alike; the recording cannot isolate it. **Phaser:** LFO phase is unknown, not judged.

## 6. Which layer: LP12

Each synth layer alone, effects off, one note, 0.5 to 1.4 s.

| Layer | Source | 1.4k | 2.8k | 4k | 5.6k | 8k | 11..16k |
|---|---|---:|---:|---:|---:|---:|---:|
| A (LP24) | core, three switches | -9.2 | -14.8 | -16.2 | -17.8 | -18.4 | -19.8 |
| | LLE | -10.6 | -14.6 | -15.3 | -14.5 | -12.5 | -12.9 |
| B (LP24, drive) | core, three switches | -6.0 | -8.0 | -16.7 | -23.3 | -29.8 | -37.5 |
| | LLE | -7.3 | -7.0 | -16.6 | -23.8 | -28.8 | -38.3 |
| C (LP12) | core default | -25.9 | -43.7 | -52.1 | -61.7 | -72.7 | -86.4 |
| | core, three switches | -7.7 | -29.2 | -39.0 | -49.2 | -60.4 | -74.2 |
| | core `--synth-fw-filter --synth-filter-drive --synth-stage-unison` | -10.5 | -33.3 | -42.3 | -52.3 | -63.4 | -77.1 |
| | LLE | -22.3 | -25.3 | -23.5 | -23.7 | -25.1 | -27.1 |

The LLE keeps a flat floor of exact harmonics from about 2 kHz up. Variants of layer C:

| Variant | Source | 1.4k | 2.8k | 4k | 5.6k | 8k | 11..16k |
|---|---|---:|---:|---:|---:|---:|---:|
| LP24 | core, three switches | -8.4 | -37.5 | -55.3 | -72.6 | -91.3 | -112.6 |
| | LLE | -8.6 | -36.9 | -53.4 | -69.5 | -83.3 | -92.3 |
| LP12, resonance 0 | core, three switches | -17.4 | -29.8 | -36.8 | -45.7 | -56.4 | -69.8 |
| | LLE | -17.9 | -24.7 | -25.8 | -27.2 | -29.2 | -31.5 |
| LP12, plain saw wave | core, three switches | -8.9 | -30.8 | -40.6 | -50.7 | -62.0 | -75.8 |
| | LLE | -17.8 | -21.4 | -19.3 | -19.6 | -21.0 | -22.9 |

- The floor comes with **LP12** and goes with LP24. Resonance, envelope amount, wave and unison do not remove it.
- The stage port of `0x1253BD` equals the stage on the same input words ([synth-filter-stage-vs-model](synth-filter-stage-vs-model.md)). So the difference is in what the firmware feeds the stage or does after it, or in the chip model. **Cause not found.**
- Hardware support: the recordings' top end is on the LLE's side in both programs, both of which have an LP12 layer. A mix cannot prove that the floor itself is on hardware.

## 7. B, scene II

Three chords (LP12 Super Saw pad with organ), energy between the hits is not separated.

| Source | 355 | 710 | 1.4k | 2.8k | 4k | 5.6k | 8k | 11..16k | S-M | S-M above 1.4 kHz |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| recording | -9.1 | -12.2 | -15.7 | -20.3 | -21.9 | -22.3 | -26.1 | -30.4 | -9.0 | -7 to -4 |
| core default | -4.6 | -12.5 | -22.4 | -28.3 | -28.0 | -27.4 | -28.9 | -27.7 | -3.6 | -34 to -7 |
| core, three switches | -4.6 | -12.6 | -23.5 | -31.1 | -33.4 | -35.1 | -38.7 | -43.2 | -3.2 | -4 to -3 |
| LLE | -6.7 | -6.4 | -14.0 | -21.0 | -22.9 | -25.3 | -29.1 | -32.4 | -4.4 | -4 to -3 |

- The LLE is within 3 dB from 1.4 to 16 kHz. The default core's agreement above 8 kHz comes with a much wrong shape below it.
- **Envelope:** in 1.4 to 8 kHz the recording holds within 5 dB over 2.4 s after a chord change, while core and LLE fall 10 to 13 dB (stored amp decay 2.85 s). Not attributed: backing hits, organ, or a state other than the file.
- **Delay time:** onset autocorrelation of the whole file has a peak at 156 ms (layer A stores 156 ms) beside the rhythm's 333 and 666 ms. Weak evidence.

## 8. Delay and reverb, A

Layer C alone (366 ms, mix 0.24, feedback 0.14), a 100 ms note, echo level against the dry note: core -18.3 and -40.5 dB, LLE -12.9 and -31.3 dB.

Release tail after the last lead note, 100 ms steps, dB against the held note:

| Source | 0.1 s | 0.3 s | 0.5 s | 0.7 s | 0.9 s |
|---|---:|---:|---:|---:|---:|
| recording | -9 | -17 | -25 | -31 | -38 |
| core default | -10 | -18 | -22 | -21 | -29 |
| LLE | -4 | -15 | -21 | -28 | -39 |

The core tail is the reverb (with reverb off it is at -64 by 0.9 s). The LLE output was identical with `--fx-reverb 6` and `off` on this program's synth layers, so it says nothing about the reverb.

## 9. What the mp3 cannot tell

- Velocities, and therefore filter velocity depth and layer balance.
- Knob, wheel, pedal and swell positions; whether the files are the state played.
- Recording gain, any processing on the way, and the noise floor near the top.
- Phaser and LFO phase; the 20 ms delays (they merge with pitch periodicity).
- In B: the programme material under the backing hits, so no figure for the choir, pianos, split balance or scene I.
- Stereo width of a source before the recording chain.

## 10. Method and reproduction

```bash
ns4 render-patch x --program-file P.ns4p --backup BANK.ns4b --events keys.json --wav core.wav \
    [--cc 8:127@0] [--synth-stage-unison --synth-filter-drive --synth-fw-cutoff]
# LLE: EEPROM with the program (tools/make_program_eeprom.py), boot log from the SAME EEPROM
python tools/arm_bulk_tables.py capture CODE.bin SRAM.bin --eeprom DIR/arm/eeprom.bin --out bulk
NS4_LLE_FIR_ACCEL=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1 NS4_LLE_PRU_DELAY=1 \
  lle_engine_run --dir DIR --boot-log bulk/boot_log.jsonl --sharc-tier uop --fx-routing firmware \
    --master-clock --fx-reverb 6 --volume 127 --cc 1200:4:127 --note-on T:N:100 --wav lle.wav
```

Two traps that gave wrong first results here: a boot log from a blank EEPROM leaves every synth filter word unset ([lle-synth-layer-gain-path](lle-synth-layer-gain-path.md)), and without the three FX switches a delay returns no echo ([lle-pru-delay](lle-pru-delay.md)). LLE output (43,402.34 Hz) was resampled to 48 kHz before comparing. Variants are bit edits of the program file with the CRC rewritten. Analysis scripts were scratch files and are not committed. LLE absolute level is not comparable; only shapes and ratios are used.

## Implications: fixes worth doing

Ranked by audible size on these two programs. None is done here (open PRs own synth and effect sources).

1. **Decide the stage unison default** (`--synth-stage-unison`, [D1260](../decisions/D1260-stage-unison-opt-in.md)). It is the difference between a mono and a wide lead. Take PR #1610 first.
2. **Find the LP12 difference** (s6). Probe the input and output of `0x1253BD` in one LLE voice and compare with the port's, then look at what the strip does after the stage. No port change until the cause is known.
3. **Leslie:** add this clip to the evidence for the firmware Leslie; the blocker stays CPU.
4. **Delay wet level:** compare the core's wet gain with the FX core words for one stored mix (s8).
5. **Reverb tail on a synth unit:** first make the LLE render it, then compare.

## Follow-ups

- Whether the LP12 floor is real: a hardware recording of one Super Saw note through LP12 at a low cutoff, effects off, settles it in one take.
- Delay level and reverb tail: one short note with effects on, then off.
- B scene I, its pianos and choir: needs a recording without the backing hits.
