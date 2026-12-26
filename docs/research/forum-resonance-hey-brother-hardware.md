# Two forum programs with hardware audio: a pad and arpeggio program, and a split trombone lead

- **Checked:** 2026-12-26, OS v1.66, core at `ce0838d0`.
- **Sources (local, never committed):** two `.ns4p` with one mp3 each of a real Stage 4, shared on a user forum and supplied by the owner (called **Resonance** and **Hey Brother** after the songs played); the factory bank; `ns4 render-patch`; `lle_engine_run` (firmware routing, Master Clock, `--fx-reverb` with one reverb type per run, `NS4_LLE_FIR_ACCEL=1`, `NS4_LLE_SY_LAYERS=1`, velocity 80 to 100). Derived numbers only: no audio, program, sample or note list of a performance is tracked.
- **Question:** where do the core and the LLE differ from the hardware on these two programs, and why?

All measurements are EMPIRICAL: one recording each, estimated notes, unknown velocity and recording chain, lossy source. No constant was tuned, no default changed, no source file edited.

## 1. Short answer

| # | Finding | Evidence | Strength |
|---:|---|---|---|
| 1 | The default core picks a SAMPLES zone by the struck key and ignores the layer octave. The trombone (octave -1) plays a zone one octave too high, pitched down: 10 to 35 dB short at harmonics 7 to 12. `--sample-pitch fw` closes it | hardware, firmware census ([sample-pitch-census](sample-pitch-census.md) s4), core | strong |
| 2 | A SAMPLE layer whose sample is not found plays a raw sawtooth. On Hey Brother it dominates the mix | code (`synth/render.rs`, the `render_va` branch), solo render | certain for the core; hardware behaviour not known |
| 3 | The B3 key click (native noise burst, no firmware counterpart, [organ-bleed-click](organ-bleed-click.md) s4) puts 11 to 31 dB of extra treble into the whole Resonance mix | click on and off against the recording | strong that the default is too bright here |
| 4 | `ns4 convert --to-ns4p` drops the zone codes, synth sustain, pitch stick and hold flags, and ignores a scene mask edit | unedited round trip of both programs | certain |
| 5 | Resonance, click off: the core is +8 to +12 dB at 120 to 250 Hz and +2 to +6 dB at 1 to 2 kHz against 500 Hz to 1 kHz, and its 8th note pulse is 2 dB deep against 11 dB | hardware, core | real, cause not separated |
| 6 | The LLE and the core disagree by about 39 dB on the level of the analog saw layer (Resonance Synth C) against the Super Saw layer, and on how fast it dies | solo renders of both | open; the recording cannot decide |

Pump rate, delay times, arpeggio step and the Super Saw's decaying spectrum agree with the hardware (section 5).

## 2. The two programs

Read with `ns4 inspect --json` and `tools/ns4_inspect.py --decode`. Times are the decoded values; Hz and ms of knobs are the core's tables.

### 2.1 Global

| | Resonance | Hey Brother |
|---|---|---|
| Master Clock | 74 BPM, no key restart | 125 BPM, no key restart |
| Split | on, Mid point only, key 48 | on, Mid point only, key 77 |
| Zone codes (organ A, B, piano A, B, synth A, B, C) | 0, 5, 6, 0, 5, 5, 5 | 5, 5, 0, 5, 0, 0, 6 |
| So | organ A and piano B below 48, piano A from 48, synths everywhere | piano A, synth A, B below 77, synth C from 77 |
| Scene I | organ A, piano A, synth A, C | piano A, synth A, B, C |
| Scene II | adds piano B and synth B | piano A, synth A, C |
| Transpose, master compressor, global FX | off | off |
| Synth sustain pedal (A, B, C) | off, on, on | on, on, off |
| Synth hold (A, B, C), KB Hold | on, off, on; off | on, on, on; off |
| Pitch stick | synths A, B, C | synths A, B |

### 2.2 Organ and piano

| | Resonance | Hey Brother |
|---|---|---|
| Organ | B3, drawbars 52, no percussion, no vibrato, Leslie on, slow, drive 2.4; level 0.55; reverb Cathedral 0.51 | not in any scene |
| Piano | Electric `EP4 Mk5 80s Lrg 6.1` (factory bank: yes), Soft timbre, Medium touch, string resonance, pedal noise; layer B Unison 2 | Grand `White Grand XL 6.3` (yes), octave +1, Light touch, level 0.80 |
| Piano levels A, B | 0.34, 0.35 | 0.80 (B not in a scene) |
| Piano FX | amp mode 8 drive 0.16; A-Pan 0.57 rate 0.27; analog chorus 0.25; delay 540 ms (1/4 triplet) mix 0.50 feedback 0.50; reverb Hall 0.66; wheel to EQ mid frequency | reverb Stage 0.38 |

### 2.3 Synth layers

| | Res A | Res B (scene II) | Res C | HB A | HB B | HB C |
|---|---|---|---|---|---|---|
| Source | Analog Super Saw | Wave table (Digital) | Analog Saw | Analog Shape Sine Saw | sample | sample `Trombone Soft_ST 4.1` |
| In factory bank | n/a | n/a | n/a | n/a | **no** (id 3421855808) | yes |
| Level, octave | 0.17, 0 | 0.53, 0 | 1.00, 0 | 0.00 (wheel to 1.0), +1 | 0.64, +1 | 0.99, -1 |
| Unison | 3 | 3 | 3 | 3 | 2 | 3 |
| Osc Ctrl (0..10) | 3.5 | 0 | 0 | 3.3 | 0 | 0 |
| Filter | LP12 1.2 kHz | LP24 62 Hz | LP24 14 Hz | LP12 4.4 kHz | off | Ladder24 5.6 kHz |
| Resonance, drive | 0.36, 0 | 0.17, 0 | 0.34, 0.67 | 0, 0 | off | 0, 0 |
| Env amount, key track, velocity | 0.22, 0, on | 0.35, 0, off | 0.50, 2, off | 0, 0, off | off | 1.0, 0, off |
| Filter env A, D, R (ms) | 169, 9540, 432 | 3.5, 1130, 2360 | 49, 2360, 915 | 0.5, 1820, 3 | off | 0.5, 1940, 3 |
| Amp env A, D, R (ms) | 456, 45000, 15000 | 0.5, 2510, 736 | 0.5, 3220, 4890 | 3, 45000, 3 | 0.5, 45000, 244 | 0.5, 10000, 340 |
| Amp velocity | 0 | 0 | 2 | 0 | 2 | 0 |
| LFO | 3.8 Hz triangle to Osc Ctrl 0.23 | off | off | off | off | off |
| Wheel morph | cutoff -0.06 | cutoff +0.07, env amount +0.15 | cutoff +0.20 | level +1.0 | none | none |
| Aftertouch morph | none | resonance +0.37 | none | none | none | none |
| Arpeggiator | off | Poly, Master Clock 1/16, range 25, 16 step pattern with accent and pan | off | off | off | off |
| Vibrato mode | off | off | off | off | off | off |
| Amp / EQ | EQ bass +4, mid -5 dB | amp mode 9, mid -12 dB | bass -7.75 dB | treble +2.75 dB | treble +2.75 dB | treble +14.5 dB |
| Mod 1 | Pump 0.24 (own rate 0.09) | A-Pan 0.37 | none | Pump 1.0, Master Clock | none | none |
| Mod 2 | analog chorus 0.64 | none | none | none | none | analog chorus 0.24 |
| Delay | 0.16 mix, free | 405 ms (1/8), ping pong, filter, feedback effect 1, 0.33 mix | 203 ms (1/16), ping pong, filter, 0.37 mix | off | off | off |
| Reverb | Cathedral 0.37 | Stage 0.35 | Room 0.13 | off | Stage 0.28 | Hall 0.27 |

Stored sample ids on analog and wave layers are leftovers and need no sample. Organ, piano and both FX sets otherwise load with no missing file. Hey Brother's synth B sample is not one of the 195 factory `.nsmp4` (nor a version-suffix variant of one that was tried), so its sound is absent from every render here. Its lead-in synth is stored as **Shape Sine Saw**, not the Super Saw of the post; the file is authoritative.

## 3. What was played

| | Method (EMPIRICAL) | Result | Confidence |
|---|---|---|---|
| Resonance chords | spectral peaks per half bar (1.622 s) from 0.28 s | an 8 half bar cycle of E, A and B chords with a left hand bass note, to about 51 s | good for pitch class and timing, voicing approximate |
| Resonance scene | the bass register shows an organ 16' tone and a second tone an octave up | scene II (piano B and synth B exist only there) | ASSUMED from those two tones |
| Hey Brother chords | peaks per chord | G minor, E flat, F, then G minor held | good to 13 s, rough later |
| Hey Brother lead | 20 ms pitch track | one trombone line, 13.1 to 30.2 s | good |
| Controllers | level and timbre changes | Hey Brother wheel up between 8.8 and 9.8 s | time approximate, position unknown |

## 4. Spectra

Bands in dB against 500 Hz to 1 kHz, mono.

**Resonance, 0.5 to 6.5 s**

| Source | 30..120 | 120..250 | 250..500 | 1..2k | 2..4k | 4..8k | 8..16k |
|---|---:|---:|---:|---:|---:|---:|---:|
| recording | -0.5 | 4.3 | 10.9 | -11.6 | -29.7 | -47.4 | -65.0 |
| core default | 7.7 | 14.9 | 13.8 | -4.1 | -9.7 | -15.1 | -19.3 |
| core, `--organ-key-click off` | 7.8 | 14.9 | 13.9 | -5.3 | -19.6 | -35.7 | -50.7 |
| + `--synth-fw-cutoff --synth-arp-step-law` | 3.1 | 10.2 | 10.9 | -5.6 | -13.5 | -29.8 | -49.6 |
| LLE (no piano) | 3.4 | 4.5 | 10.7 | -11.1 | -22.3 | -34.8 | -53.1 |

The LLE row looks close and is not. Split by window, it is mostly the chord attacks:

| Window in each half bar | Source | 120..250 | 250..500 | 1..2k | 2..4k | Level dB |
|---|---|---:|---:|---:|---:|---:|
| 0.05 to 0.4 s | recording | 7.8 | 10.3 | -10.4 | -28.8 | -20.2 |
| | core, click off | 15.3 | 12.3 | -5.4 | -18.2 | -39.6 |
| | LLE | 14.4 | 16.6 | -12.3 | -24.2 | -29.6 |
| 0.6 to 1.55 s | recording | 4.7 | 7.8 | -10.5 | -25.0 | -21.4 |
| | core, click off | 13.6 | 14.0 | -4.7 | -19.1 | -38.5 |
| | LLE | 4.9 | 6.1 | -4.9 | -8.9 | -54.6 |

The recording holds its level (1.2 dB apart); the LLE falls 25 dB. So the LLE is **not** a reference for this program's balance.

**Hey Brother, lead section, 13.2 to 17.0 s** (left channel; the right channel of the mp3 is silent)

| Source | 120..250 | 250..500 | 1..2k | 2..4k | 4..8k |
|---|---:|---:|---:|---:|---:|
| recording | -16.7 | -4.7 | -2.8 | -12.3 | -29.4 |
| core default, synth B off | 7.2 | 7.9 | -4.6 | -18.8 | -45.3 |
| + `--sample-pitch fw` | 0.4 | 1.0 | -4.4 | -15.8 | -38.6 |

With synth B left on, the fallback saw dominates: the core reads almost the same bright bands in every section (1..2k about -2, 4..8k about -9).

## 5. Laws that were compared

| Law | Recording | Core | LLE | Verdict |
|---|---|---|---|---|
| Pump period (125 BPM) | 480 ms | 478 ms | 480 ms | agree |
| Pump depth and shape | 14 to 15 dB in the mix | Synth A alone 26 to 28 dB, a ramp up in dB | Synth A alone 25 to 27 dB | core and LLE agree; hardware depth of the layer alone cannot be read from a mix |
| Piano delay (1/4 triplet) | level line at 1.843 Hz | 1.849 Hz | n/a | agree |
| Arpeggio step, 1/16 at 74 BPM = 202.70 ms | about 203 ms (202.6 to 203.9 by 12 s window) | 202.70 ms with a held chord | 203 ms | agree |
| Same, 20 ms key gaps between chords | n/a | 205.24 ms default, 202.72 with `--synth-arp-step-law` | n/a | known gap ([#1568](https://github.com/ymatrix1/nd-matrix-1/pull/1568)): the default stops its clock with no key down |
| 8th note level pulse, 300 to 1500 Hz | 11 dB | 2 dB (arp layer alone 15 dB) | 9 dB | core buries the arp layer |
| Release tail, 53.5 to 59.5 s, 1, 2, 2.8, 4 kHz against 250..500 | -14.8, -27, -35, -43 | Synth A: -17, -31, -38, -47 | not run | default cutoff and resonance within 4 dB |
| Same with `--synth-fw-cutoff` | | -10, -22, -29, -38 | | 5 to 8 dB brighter than hardware here |
| Stereo, side over mid, whole clip | -5.1 to -5.6 dB | -4.4 to -4.7 dB | -7.3 dB | close |
| Stereo in the tail | -3.3 dB | -4.8, -1.8 with `--synth-stage-unison` | not run | between the two |
| Super Saw partial spread in the tail (rms, +/-49 cents) | 17 cents | 14.0, 14.8 with stage unison | not run | not resolved: chorus, reverb and noise are in it |

### 5.1 Trombone harmonics

Median of six lead notes, dB against harmonic 1.

| Source | h2 | h3 | h4 | h5 | h6 | h7 | h8 | h9 | h10 | h11 | h12 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| recording | -1 | -6 | -9 | -18 | -28 | -28 | -31 | -34 | -39 | -46 | -52 |
| core default (synth C alone) | -4 | -7 | -10 | -20 | -28 | -38 | -49 | -63 | -68 | -81 | -78 |
| core `--sample-pitch fw` | 0 | -3 | -10 | -14 | -21 | -28 | -34 | -38 | -46 | -53 | -56 |

- The cause is the zone: the default render matches the stored stroke near 938 Hz (`sample_dump`), one octave above the sounding note.
- Ruled out by bit flips in the original file: the filter (off and envelope 1.0 render alike), Mod 2 and the reverb (neither darkens).
- The LLE plays it brighter than both (h8 -20, h10 -25 on three notes), with a sample bound without its preset ([sample-stream-audio](sample-stream-audio.md)); it is not used here.

### 5.2 What the LLE says about Resonance synth C

| Solo render, one half bar | 100 ms | 200 ms | 300 ms | 500 ms |
|---|---:|---:|---:|---:|
| core default | -7 | -13 | -21 | -22 |
| core `--synth-fw-cutoff` | 0 | -9 | -12 | -14 |
| LLE | 0 | -12 | -28 | -43 |

Over the first 6 s, the LLE has synth C 24 dB above synth A and the core has it 15 dB below. The amp decay is stored as 3.2 s, so a 40 dB fall in half a second needs an explanation (the filter envelope closing over a 14 Hz base cutoff is a candidate, ASSUMED). `--synth-fw-cutoff` moves the core layer to within 4 dB of the LLE from 120 to 500 Hz but stays 4 to 22 dB darker above 1 kHz and 8 dB lower in level.

## 6. What the recordings cannot tell

- Absolute level, and any level or EQ on the way into the file.
- Velocity, so the balance of piano against synths (the piano follows it, most of these synth layers do not).
- Wheel, aftertouch, pedals and knob moves. Aftertouch moves synth B's resonance and `render-patch` cannot send it.
- The OS version of the instrument, and whether the stored file is the exact state played.
- Stereo width of Hey Brother (one channel is silent, 64 kbps). Above about 8 kHz neither mp3 is evidence.
- The level of the pumped layer and the pad's Unison detune, which are never alone long enough.

## Implications

Fixes worth doing, in order. The synth and effect sources belong to open pull requests, so none is made here.

| # | Fix | Why | Note |
|---:|---|---|---|
| 1 | Pick the SAMPLES zone with the layer octave by default (flip `--sample-pitch fw`, a [D22](../decisions/D022-opt-in-firmware-paths-in-nord-core-defaults-change-only-when.md) decision) | finding 1, firmware and hardware agree; it also adds the vibrato of [forum-recordings-hardware-vs-models](forum-recordings-hardware-vs-models.md) | not part of [#1595](https://github.com/ymatrix1/nd-matrix-1/pull/1595) |
| 2 | Play silence, and say the sample is missing, instead of the sawtooth | finding 2 | ASSUMED that hardware does not invent a wave |
| 3 | Review the default B3 key click: make it opt-in until there is a firmware or hardware basis | finding 3 | do not fit its level to this clip |
| 4 | Make `convert --to-ns4p` keep the global fields it reads | finding 4, repository rule 5 (lossless round trip) | |
| 5 | Trace Resonance synth C in the LLE (level word, filter word and envelope over one note) and compare with `--synth-fw-cutoff` | finding 6, then finding 5 | |

Not supported by this evidence: flipping `--synth-fw-cutoff` (brighter than the hardware on the Super Saw tail).

## Follow-ups

- Find the Hey Brother strings sample (not in the factory bank) and repeat its first 13 s.
- A recording of synth C of Resonance alone, held, decides finding 6.
- A held B3 chord at this registration from hardware decides the click level.
- Let `render-patch` send channel aftertouch.
