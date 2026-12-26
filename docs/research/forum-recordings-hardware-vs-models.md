# Two forum recordings against the core and the LLE: an arpeggiated SUB step and a sample pad

- **Checked:** 2026-12-24, OS v1.66, core at `e2dde56d2`.
- **Sources (local, never committed):** two forum recordings (mp3) of a Stage 4 playing `Hungry like the wolf` and `Too young` with the matching `.ns4p`, supplied by the owner; the factory bank; `ns4 render-patch`; `lle_engine_run` (firmware routing, Master Clock, velocity 100). Derived numbers only: no audio, program, sample or note list of a performance is tracked.
- **Question:** how do the arpeggiated SUB step and the brightness of the sample pad compare with hardware, and is each difference a port gap (core against LLE) or in neither model? Can the held keys of an arpeggio be found by rendering candidates?

All measurements are EMPIRICAL: one recording each, unknown velocity, unknown recording gain and chain, lossy source. No constant was tuned and no default changed.

## 1. Differences, ranked

The order is a judgement of size and audibility (ASSUMED).

| # | Program | Difference | Where it sits |
|---:|---|---|---|
| 1 | Too young | The default core plays the sample pad **without vibrato**. Recording and LLE modulate at about 5 Hz | Port gap. Opt-in `--sample-pitch fw` adds it (known: [sample-pitch-census](sample-pitch-census.md) s8) |
| 2 | Wolf | Default core lacks the low thumps: 30..250 Hz is 20 dB under the recording | Port gap. Opt-in `--synth-filter-drive` closes it to 0.2 dB |
| 3 | Wolf | Default core is 3 to 4.5 dB darker than the recording above 2 kHz; the LLE is within 1.4 dB | Port gap (default core against LLE: 1.7 to 4.1 dB) |
| 4 | Wolf | Between arpeggio steps the recording falls to -23 dB; both wet models fill the gap (-16 dB core and -15 dB LLE at 25 ms, then back to -4 and -2 dB) | Neither model. Core and LLE agree dry. Cause not separated (section 3) |
| 5 | Too young | Vibrato depth in the recording is at most about a third of the models' | Neither model. Cause not identified |
| 6 | Wolf | Dry voice: the LLE is 5 dB brighter at 8..16 kHz and has width; the core is mono | Port gap |
| 7 | Too young | One sample note: against 250..1000 Hz the LLE is darker than the core by 3.4 dB at 4..8 kHz and 7.8 dB at 8..16 kHz dry (5.5 and 9.6 dB with effects). The recording's chords agree with the core within 2 dB against 1..2 kHz | Port gap; hardware side not decided (section 4) |
| - | Wolf | Pitch sequence and rhythm | No difference |

## 2. Finding the held keys of an arpeggio

`tools/arp_note_search.py` (tests `tools/tests/test_arp_note_search.py`).

**Method.** The program gives the arpeggiator (Up/Down, 2 octaves, 1/16 at 128 BPM, step 117.19 ms) and the key zone of its layer. The step grid comes from the spectral flux of the recording. Each step gets one pitch (harmonic sum). Every 1 and 2 key set of the zone (210 candidates) is rendered with the core and read by the same estimator. The score is the share of steps with the same MIDI note at the best cyclic step offset. Timbre and level do not enter it.

| Check | Result |
|---|---|
| Recording, intro with the layer alone | 30 of 30 steps repeat with a 6 step cycle, 4 distinct pitches |
| Core search, best set | exact 0.94 |
| Core search, second set | exact 0.56; octave-folded 0.94, so only the exact score separates the octave |
| Core search, all other sets | exact 0.50 or less |
| LLE render of the best 3 | exact 1.00, 0.50, 0.50 |

It worked on this program: one set stands clear and the LLE agrees. 3 key sets were not rendered: under Up/Down over 2 octaves, 3 keys make a 10 step cycle, not the measured 6.

**Limits.** One program. The step length must be known. The layer must be heard alone (one stretch of this recording). The pitch reader is a heuristic; reading both sides with it cancels its octave bias only as far as the render's waveform matches. Velocity patterns, chords inside a step and accompaniment are not handled. Cost on a shared, loaded machine: the core search took about 10 minutes with 3 jobs; the LLE runs about 200 times slower than real time.

## 3. `Hungry like the wolf`: the arpeggiated SUB step

Program (arpeggio layer): ANALOG Sub Square Saw, octave -1, Unison 3, LP24 at 10 kHz, Filter Drive 0.33, amp decay 41 ms, release 68 ms; reverb Booth 0.64, delay mix 0.17, flanger, EQ bass +5.5 and treble -5.5 dB.

**Rhythm and pitch.** The pitch sequence is the same in all three.

| | recording | core | LLE | 1/16 at 128 BPM |
|---|---:|---:|---:|---:|
| Step, ms | 117.23 | 117.20 | 117.37 | 117.19 |
| 6 step cycle, ms | 703.2 | 703.16 | 703.26 | 703.13 |

**Spectrum**, first 4 s. Bands in dB against 250..1000 Hz; centroid from 250 Hz to 16 kHz.

| Source | 30..250 | 1..2k | 2..4k | 4..8k | 8..16k | Centroid Hz |
|---|---:|---:|---:|---:|---:|---:|
| recording | -16.0 | -4.6 | -11.9 | -18.8 | -27.3 | 2322 |
| core default | -36.2 | -4.5 | -15.0 | -21.9 | -31.8 | 1826 |
| core `--synth-filter-drive` | -15.8 | -4.5 | -15.0 | -21.9 | -31.6 | 1839 |
| LLE | -14.9 | -3.8 | -13.0 | -20.2 | -27.7 | 2196 |
| core drive, program reverb off | -15.4 | -4.0 | -12.8 | -17.3 | -25.3 | 2347 |

**Dry voice**, first 1.85 s, reverb, delay and Mod 2 off in the program, LLE with `--fx-reverb off`.

| Source | 30..250 | 1..2k | 2..4k | 4..8k | 8..16k | Centroid Hz | Side over mid, dB |
|---|---:|---:|---:|---:|---:|---:|---:|
| core default | -18.1 | -4.3 | -12.3 | -17.5 | -25.3 | 2582 | mono |
| LLE | -17.0 | -5.7 | -11.1 | -16.0 | -20.2 | 3065 | -6.5 |

- `--synth-layer-pan` reproduces the LLE's left/right balance (+1.6 against +1.5 dB) but not its width. With `--synth-stage-unison` too, side over mid is -20.6 dB.
- An LLE run without `--fx-reverb` does not install the effect chain and read 3667 Hz centroid on the same program. Use `--fx-reverb off` for a dry reference.

**Envelope of one step**, above 250 Hz, 5 ms bins averaged over the steps, dB against each row's maximum.

| Source | 10 ms | 25 ms | 50 ms | 75 ms | 100 ms |
|---|---:|---:|---:|---:|---:|
| recording | -7 | -4 | -8 | -17 | -23 |
| core default | -13 | -16 | -4 | -7 | -11 |
| LLE | -8 | -15 | -3 | -2 | -8 |
| core dry | -10 | -24 | -49 | -64 | -58 |
| LLE dry | -9 | -24 | -49 | -60 | -51 |

- The dry envelope is port-equal. `--synth-settled-rates` does not change it here.
- The recording has one attack, a plateau of about 40 ms and a decay. At 10 and 25 ms it is above every model row; from 50 ms it lies between the dry and the wet models. A longer envelope on hardware could explain the early part, and less ambience than the models the later part. One recording cannot separate or confirm either. The reverb wet level matches the LLE ([reverb-wet-level-lle](reverb-wet-level-lle.md)) and was not measured on hardware.

## 4. `Too young`: the sample pad

Program (pad): one string sample from the factory bank, filter off, amp attack 139 ms, release 265 ms, vibrato On; reverb Room 0.37, delay mix 0.32, EQ bass -11.25 dB. An electric piano plays below it and has nothing above 1 kHz. The notes for the core renders are an automatic transcription of the intro (scratch, not committed). Scene II (the lead) was not examined.

**Vibrato.** 21 partial tracks (7 held notes of four chords, harmonics 1, 2 and 4); dominant line from 2 to 10 Hz.

| Source | Median peak, cents | Median rate, Hz | Tracks at 4.7..5.6 Hz |
|---|---:|---:|---:|
| recording | 12.5 | 5.2 | 76 % |
| core default | 9.3 | 6.2 | 14 % (no vibrato: this is the floor) |
| core `--sample-pitch fw` | 38.2 | 5.0 | 95 % |
| core `--sample-pitch fw --synth-vibrato-law` | 41.9 | 5.0 | not counted |

On one probe note (key 60) the core with `--sample-pitch fw` reads 32 to 34 cents and the LLE 34 to 44 cents, both at 4.9 to 5.1 Hz. The recording's depth is close to the floor of the method, so its value is rough; its rate is not. The manual says the Vibrato Amount range differs per sample (p.37, OQ81). Neither the core nor the LLE stand-in (a sample bound without its preset) applies one (ASSUMED candidate).

**Brightness**, mean of the five chords. Bands in dB.

| Source | 1..2k | 2..4k | 4..8k | 8..16k | 2..4k | 4..8k | 8..16k |
|---|---:|---:|---:|---:|---:|---:|---:|
| | against 250..1000 Hz | | | | against 1..2 kHz | | |
| recording | -1.7 | -0.8 | -10.2 | -19.5 | +0.9 | -8.5 | -17.8 |
| core, pad and piano | -5.3 | -2.6 | -13.7 | -23.6 | +2.7 | -8.4 | -18.3 |
| core, pad only | -1.6 | +1.2 | -9.9 | -19.8 | +2.8 | -8.3 | -18.2 |

- The pad's tilt above 1 kHz matches the recording within 2 dB on the mean; single chords differ by up to 5 dB (2..4 kHz).
- The full mix is 2 to 4 dB darker against 250..1000 Hz. That is the low band balance of piano and pad, which depends on the unknown velocity. Not attributed.
- `--sample-pitch fw` changes these numbers by 0.2 dB or less.

**Core against LLE**, one note (key 60, velocity 100: the only stroke the harness feeds, so chords were not compared). Bands against 250..1000 Hz.

| Run | 1..2k | 2..4k | 4..8k | 8..16k |
|---|---:|---:|---:|---:|
| core dry | -5.2 | -9.2 | -20.2 | -31.4 |
| LLE dry | -6.6 | -11.4 | -23.6 | -39.2 |
| core with effects | -3.9 | -7.9 | -19.1 | -30.5 |
| LLE with effects | -7.3 | -12.3 | -24.6 | -40.1 |

**Envelope.** Dry, core and LLE fall alike after note off (-4 dB at 50..100 ms, -19 dB at 100..150 ms); in the attack the core gets within 10 dB of the held level one 50 ms bin earlier. Against the recording, the attack of the last chord agrees within 2 dB per 100 ms and the release slope is similar; the note off times of the transcription are too rough for more.

## 5. Reproduce

```bash
cargo build --release -p nord-core --bin ns4 -p nord-tools --bin lle_engine_run
# keys of the arpeggio; --confirm needs an LLE image directory
python tools/arp_note_search.py wolf.ns4p wolf.wav --from-s 0 --to-s 4 --step-s 0.1171875 \
    --lo 89 --hi 108 --max-keys 2 --steps 18 --period 6 --confirm 3 --lle-dir DIR
# renders: default, then one opt-in flag
ns4 render-patch wolf.ns4p --events keys.json --wav core.wav [--synth-filter-drive]
ns4 render-patch x --program-file young.ns4p --backup BANK.ns4b --events keys.json \
    --wav core.wav [--sample-pitch fw]
```

Band, envelope and vibrato numbers came from scratch scripts that are not committed: Welch power with a Hann window of 8192 samples at 48 kHz; RMS in 5 ms bins; partial frequency from 4096 sample windows every 10 ms. LLE output (43,402.34 Hz) was resampled to 48 kHz in the frequency domain.

## Implications

- Both open measurements of [synth-pluck-hardware-vs-lle-drive-envelope](synth-pluck-hardware-vs-lle-drive-envelope.md) are done.
- Hardware evidence now backs two opt-ins: `--sample-pitch fw` for vibrato on sample layers and `--synth-filter-drive` for the low band of a driven voice. Neither is flipped here.
- Finding keys by render and compare works for a monophonic arpeggio with a known program.

## Follow-ups

- A hardware recording of the same SUB step with all effects off separates envelope from ambience (difference 4).
- A sample note recorded dry from hardware decides the vibrato depth (OQ81) and the top octave (differences 5 and 7).
- Attribute the dry SUB brightness and width gap between core and LLE (difference 6).
- Let the LLE harness feed one stroke per note, so sample chords can be compared.
