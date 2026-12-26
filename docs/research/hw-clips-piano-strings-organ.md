# Two more hardware recordings with their programs: key click, piano key-up, pedal noise and the sample layers

- **Checked:** 2026-12-26, OS v1.66, core at `ce0838d0`. After a rebase on `12a81fa5`, the click (s6, 9.1 against 9.6 dB), the pedal steps (s7, equal) and the long-hold release (byte-identical render) were run again.
- **Sources (local, never committed):** two `.ns4p` files (`Piano-Strings`, `Fix You`) with an mp3 of a real Stage 4 playing each, posted on a user forum and supplied by the owner (the forum was not fetched); the factory bank (RevK v1.66); `ns4 render-patch`; `lle_engine_run` through `lle_census_native`, `lle_layer_solo`, `tools/lle_layer_parity.py` and `lle_full_census.run_oracle`; a local run of the `transkun` piano transcriber. Derived numbers only: no audio, program, link or note list of a performance is tracked.
- **Question:** what do the two programs set, and where do the core and the firmware path (LLE) differ from the recordings?

All hardware figures are **EMPIRICAL**: one lossy recording per program (Piano-Strings 160 kbps, Fix You 64 kbps). No constant was tuned and no default changed. No source file was edited.

## 1. Fixes worth doing

The order is a judgement of size and audibility (ASSUMED).

| # | Difference | Recording | Core | LLE | Proposed work |
|---:|---|---|---|---|---|
| 1 | B3 key click is far too loud (s6) | about -35 dB under the organ | noise burst, about -2 dB in chords | -31 dB on one note | Replace the ASSUMED noise burst with the firmware's unsmoothed weight step. Switching the burst off is not enough: it leaves -54 dB |
| 2 | Piano key-up sample stands out at note off (s7) | no bump at key or pedal release | +9 to +35 dB jump | +48 dB jump | Core equals firmware, so find what attenuates it on the instrument. Do not tune to these clips |
| 3 | Modelled pedal noise is audible, the recording has none (s7) | no step at 28 pedal presses | +11 dB step at 25 to 60 Hz | plays none | Owner decision on the default ([D1424](../decisions/D1424-modelled-pedal-noise-is-the-default.md)) |
| 4 | Unison 3 on a sample layer (s8) | level not separable from the wheel | 5.4 dB under the LLE | reference | Census `--sample-pitch fw` over several notes: on one note it is 3.7 dB over the LLE |
| 5 | Sample layers against the piano (s8) | wheel unknown | 0 to 8 dB louder than LLE; brighter at low keys | reference | Level census with each sample bound with its preset |
| 6 | Organ reverb tail cannot be compared yet (s9) | no organ release in the clips | about half the LLE's decay rate | organ reverb type not controlled by the harness | Make `--fx-reverb` or the recall reach the organ unit, then compare |

## 2. The programs

`ns4 inspect --json`. "Level" is the stored 0..127 value. Both programs: tempo 120, no split, no transpose, no master compressor, no global effects.

### Piano-Strings

| Layer | Sound | Level (wheel full) | Scene I | Scene II | Envelope, other | Effects |
|---|---|---:|---|---|---|---|
| Piano A | Royal Grand 3D XL 6.1 | 127 | on | on (empty-mask rule) | touch Medium, String Res on, Pedal Noise on, Soft Release off | EQ bass -7, mid +6, treble +5 dB; compressor 54, slow; reverb off |
| Piano B | White Grand XL 6.3 | 127 | off | off | | |
| Synth A | SwingStr Leg Soft Cls ProjectSAM 4.1 | 59 (127) | on | off | release 467 ms, filter off, velocity 2 | EQ -7.25 / -11 / -3; compressor 60; Cathedral Chorale, Bright, 52 |
| Synth B | OrchStrings Legato KH 4.1 | 59 (127) | on | off | release 244 ms, filter off, velocity 3 | EQ +5.75 / -11 / -3; compressor 60; Cathedral Chorale, Bright, 52 |
| Synth C | Cello Chamberlin M35 4.1 | 99 | off | on | release 50 ms, vibrato mode 4 | EQ 0 / -6.5 / -4; compressor 60; ping-pong delay, mix 26; Hall Chorale, Bright, 30 |
| Organ | B3 | 127 | off | off | | |

- Scene II enables Piano and Synth with no piano layer in its mask, so the firmware adds piano layer A ([engine-routing](engine-routing.md) s7). Scene II is therefore **piano A and the cello, without the two string layers**. The poster describes it as adding a cello.
- Wheel morph: the level of Synth A and B. No aftertouch or control pedal morph.

### Fix You

| Layer | Sound | Level (wheel full) | Scene I | Scene II | Envelope, other | Effects |
|---|---|---:|---|---|---|---|
| Organ A | B3, drawbars `6 3 5 3 0 0 0 0 0`, octave +1 | 127 | on | on | percussion, vibrato and rotary off | amp / EQ unit off (its stored EQ is inactive); Hall, Normal, 65 |
| Synth A | Cathedral Organ SR 4.1 | 0 (27) | on | on | unison 3, release 144 ms, velocity 1 | Stage, Normal, 33 |
| Synth B | analog SuperSaw | 0 | off | off | | |
| Synth C | Spitfire StringQuintet Fast 4.2 | 28 | off | on | release 2.67 s | Stage, Normal, 24 |
| Piano A | White Grand XL 6.3 | 73 | off | on (empty-mask rule) | String Res on, Pedal Noise on | Stage, Normal, 53 |
| Piano B | White Grand XL 6.3 | 103 | off | off | | |

- Wheel morph: the level of Synth A only, 0 to 27.
- "Organ and synth off at the end" is a panel action and is not in the file.

**Pedals.** The files store the scene II masks and the synth SUSTPED flags (all on). What the triple pedal does (the poster's "left pedal selects scene II") is a global setting and is not in a program.

**Libraries.** The six sample and two piano sounds above are all in the factory bank, and `render-patch` loads them from it.

## 3. What an mp3 cannot tell

Absolute level (the two files sit 0 and about 13 dB away from the core), recording chain and trimming, mod wheel and volume positions, key velocities, OS version, global settings (Key Click Level, pedal assignments), and whether the instrument has a pedal noise file loaded.

## 4. Method

| Step | How |
|---|---|
| Notes and pedal | `transkun` on 16-bit WAV (a float WAV gives garbage notes) |
| Fix You organ keys, 0 to 42 s | non-negative least squares of 0.5 s spectra against one core render per key; the result is a clean repeating chord loop |
| Scene and wheel | rendered with `--cc 8:127@T` and `--cc 1:V@T` |
| LLE | each layer alone on the census configuration, `--mixed-piano`, velocity 100, plus purpose-built note scripts for sections 7 to 9 |
| LLE limits | 43,402 Hz output (resample or read the header rate); one reverb type per run; samples bound without their preset (ASSUMED stand-in) |

**Timeline read from the audio** (EMPIRICAL). Fix You: B3 alone to about 29 s, the wheel brings the cathedral organ at about 29 s, scene II from about 42 s. Piano-Strings: strings clearly raised at about 45 to 57 s; where scene II was held could not be separated.

## 5. What agrees

| Item | Result |
|---|---|
| Piano colour, dry, core against LLE | within 0.2 dB per band from 120 Hz to 10 kHz at keys 36 and 60; with EQ and compressor within 2.3 dB |
| B3 steady partials, core against recording | mostly within 3 dB over 65 to 1,300 Hz; two partials between 600 and 700 Hz are 4 to 4.4 dB weaker in the core |
| B3 dry, core against LLE | within 0.6 dB per band from 120 Hz to 2 kHz, 1.9 dB at 2 to 5 kHz |
| Cathedral organ, core at full wheel against recording | 1 to 8 kHz bands within about 4 dB, against the organ's level |
| Sample envelopes, core against LLE | attack, held part and release have the same shape at keys 36 and 60 |

**Not decided.** Piano colour against hardware depends on velocity: scaling the transcribed velocities by 0.6 to 1.3 moves 2 to 4 kHz from -42 to -20 dB (against 120 to 500 Hz), and the recording's -21 dB lies inside that range. The compressor cannot be isolated in either clip; its gain words are already VERIFIED ([fx-compressor-row](fx-compressor-row.md)). Balance between piano, strings and cello depends on the wheel and the scene.

## 6. B3 key click

Level of the loudest 10 ms at 2 to 8 kHz around an onset, against the organ's own RMS. The B3 plays alone, with its amp / EQ unit off.

| Source | Chords (median of onsets) | One note (key 62, dry) |
|---|---:|---:|
| recording | -35.2 (23 onsets, reverb on) | |
| core default | -2.2 (43 onsets) | +9.6 |
| core `--organ-key-click off` | no onset stands out | -54.4 |
| LLE | | -31.4 |

The core has more key changes than the recording has onsets because the chord keys were read in 0.25 s steps. Spectrum of the click, dB against the organ's RMS:

| Source | 1.5..2k | 2..3k | 3..4k | 4..6k | 6..10k |
|---|---:|---:|---:|---:|---:|
| recording | -45 | -47 | -49 | -50 | -50 |
| core default, dry | -10 | -10 | -18 | -20 | -21 |
| core click off | -58 | -66 | -79 | -82 | -84 |

**Cause.** [organ-bleed-click](organ-bleed-click.md) s4 found no noise generator in the firmware: a key down is weight words only, and the core's burst is ASSUMED. The recording and the LLE both back that reading. A 64 kbps mp3 can soften a transient, but not by 30 dB.

## 7. Piano: pedal noise and the key-up sample

Level change across the pedal events of the Piano-Strings transcription that have no note onset within 0.12 s (median; 100 ms after against 100 ms before).

| Events | Band | recording | core default | core `--salamander-pedal-noise` |
|---|---|---:|---:|---:|
| 28 presses | 25..60 Hz | -0.9 | +11.0 | +4.7 |
| 7 lifts | 25..6000 Hz | -3.0 | +9.1 | +9.1 |

**Pedal noise.** The press step is the modelled noise. The firmware plays a recorded companion file instead ([piano-pedal-noise-resonance](piano-pedal-noise-resonance.md)); the factory bank has none, and an instrument may also lack it. The recording shows none either way.

**Key-up.** The lift step does not move with the noise voicing, and the piano layer alone shows it without any pedal event, so it is the key-up sample.

| Test | core | LLE |
|---|---:|---:|
| Three soft low notes held 6 s, released, dry: loudest 10 ms against the held level | +35.3 dB | +48.4 dB |
| Same, 100 to 300 ms after | +15.7 dB | +32.8 dB |
| Held level, fall from 1 s to 6 s | 12.1 dB | 21.4 dB |

In the recording the last chord's release falls from the held level without a bump, while the core's full mix jumps by 17 dB there. The core follows the firmware words ([piano-release-voice](piano-release-voice.md) s4), and the LLE here runs through the SMP post stage with its gates opened (a stand-in, [lle-mixed-program-piano](lle-mixed-program-piano.md)). So the difference is in **neither model**. The same run shows the LLE's held low notes decaying 9 dB further than the core's in five seconds, which the recording cannot judge under the strings (one test, not followed up). This is the hardware evidence that note's lead 1 asked for, although not a single isolated note. Not examined: a gain on the key-up voice that the harness does not reach, and hold-time dependence.

## 8. Sample layers

Core minus LLE level of each string layer, relative to the same figure for the piano (held 0.1 to 1.25 s, dry, velocity 100):

| Key | SwingStr (A) | OrchStrings (B) |
|---|---:|---:|
| 36 | -1.3 | +6.9 |
| 60 | +8.3 | +2.3 |

At key 36 the core's SwingStr is also 4 to 8 dB brighter than the LLE above 120 Hz against its own total; at key 60 both layers agree within 3 dB up to 10 kHz.

**Unison.** Cathedral organ layer against the B3, key 62, wheel full, dry:

| Source | Level against B3 | Side over mid |
|---|---:|---:|
| core default (`--synth-stage-unison` renders the same) | -23.3 dB | -3.6 dB |
| core `--sample-pitch fw` | -14.2 dB | -6.4 dB |
| LLE | -17.9 dB | -5.4 dB |

The default core plays detuned copies of one zone; the firmware plays neighbour zones ([synth-sample-unison](synth-sample-unison.md)).

## 9. Reverb and tail

- Core reverb types follow the program, including the variation bit (table of section 2).
- One Hall chord released, organ layer, amount 65: the core's tail is at -28 dB after 2.9 s, the LLE's at -49 dB, `--legacy-reverb` at -44 dB. The LLE render is identical with `--fx-reverb 6` and `8`, because that option reaches FX core 1 units and the organ unit is on PNO core 1. What the LLE's organ reverb holds is not verified, and [reverb-tail-bands](reverb-tail-bands.md) found port and LLE equal on type 8 at amount 127. **No fix is claimed.**
- The Piano-Strings ending falls about 12 dB/s after release. Which layers and wheel position were active, and whether the file was faded, are unknown, so it decides nothing.

## Implications

- Item 1 is backed by both the recording and the firmware and can be done without a new measurement.
- Items 2 and 3 are places where hardware is quieter than what the firmware data or the model gives. Neither is closed by changing a level to fit a clip.
- Items 4 and 5 need a census, not these clips.

## Follow-ups

- One isolated note held and released, with and without the sustain pedal, recorded on hardware (items 2 and 3).
- Ask the instrument's owner whether a pedal noise file is loaded.
- A B3 chord released into silence, for the organ reverb tail.
