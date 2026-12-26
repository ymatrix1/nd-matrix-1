# Three forum programs: hardware recordings against core and the LLE

- **Checked:** 2026-12-26, OS v1.66, core at `ce0838d0`.
- **Sources (local, never committed):** three `.ns4p` and four mp3 of a real Stage 4 playing them, shared on a user forum and supplied by the owner; the factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b`; two pianos from the vendor's public Nord Piano Library (`Bright Grand Med 6.1`, `Grand Imperial Lrg 6.1`); `ns4 inspect` / `render-patch`; `lle_engine_run`; [Transkun](https://github.com/yujia-yan/transkun) 2.0.1 run locally. Derived numbers only: no audio, program, sample or played note list is tracked.
- **Question:** what do the programs contain, do the sounds they need exist in the factory bank, and where do core and the LLE differ from the recordings?

Tags follow `.agents/rules/provenance-in-code.md`. Every audio figure here is EMPIRICAL: one lossy recording per program, unknown velocity, gain and recording chain. No constant was tuned and no default changed. The analysis scripts were throwaway, so the tables are not reproduced by a tracked tool.

## 1. Short answer

| # | Finding | Weight of evidence |
|---:|---|---|
| 1 | FM layers: default core is far darker than the hardware. `--synth-fw-fm` (with `--synth-fw-cutoff`) is close to both the hardware and the LLE (s7) | Strong: holds at velocity 60, 100 and 127 |
| 2 | The wheel's envelope-to-pitch up-bend matches: hardware, core and LLE (s6) | Strong |
| 3 | Solo grand: core's spectrum from 63 Hz to 2 kHz, chorus stereo width and EQ agree with the hardware within about 1.5 dB (s5) | Strong |
| 4 | Solo grand above 2 kHz: `--firmware-piano-deemphasis` removes a 5 to 6 dB excess at 8 and 16 kHz, but only at the transcribed velocities (s5.2) | Weak alone: velocity moves the same bands by 10 dB |
| 5 | The panel truncates 0..10 values to one decimal; core rounds them (s4) | Strong: 4 of 4 quoted values, firmware routine read |
| 6 | The LLE is not a tone reference for the piano, and its two-piano run is wrong (s8) | Strong |
| 7 | Below 60 Hz core's solo grand is about 8 dB stronger than the hardware recording (s5.3) | Open: a recording-chain high-pass would look the same |

## 2. Sounds and the factory bank

Names were resolved by `nord_name_hash` of the file stem.

| Program | Layer | Sound | In the factory bank |
|---|---|---|---|
| So Far Away | Piano A and B | Grand Imperial Lrg 6.1 | **No** |
| Don't Stop Believ | Piano A | Bright Grand Med 6.1 | **No** (the bank has `Sml`) |
| Don't Stop Believ | Piano B | White Grand XL 6.3 | Yes |
| I'm Still Standing | Piano A | DigiGrand 1 Sml 6.0 | Yes |
| I'm Still Standing | Piano B | Studio Grand 2 Med 6.2 | Yes |

No sounding synth layer plays a sample: all are FM or Analog. The stored sample ids of the FM and Analog layers are unused.

Both missing pianos are public downloads from the vendor's Piano Library. For the renders they were appended to a local copy of the backup archive under `Piano/Grand/`, which `render-patch --backup` then resolves by hash.

## 3. Settings

Knob values are on the panel's 0..10 scale (truncated, s4), rate / amount for modulation. `ns4 inspect <file> --json` prints every stored field, including those of switched-off units.

### 3.1 Global

| | So Far Away | Don't Stop | Still Standing |
|---|---|---|---|
| Split points (MIDI key), active | 41, 72, 89, all | none | 53 only, crossfade Small |
| Sections on, scene I / II | Organ, Piano, Synth / same | Piano / Piano | Piano, Synth / Piano |
| Layers on, scene I | Organ A, Piano B, Synth A B C | Piano A B | Piano A B, Synth A B C |
| Layers on, scene II | adds Piano A | Piano A | Piano A |
| Transpose | off | off | **on, +1** |
| Tempo | 120 | 120 | 120 |
| GLOBAL effect flags (Comp, Delay, Reverb) | off | off | off |

### 3.2 So Far Away

Zones: 1 below key 41, 2 keys 41 to 71, 3 keys 72 to 88, 4 from key 89.

| Layer | Zone, level | Sound and controls | Effects |
|---|---|---|---|
| Piano B (scenes I, II) | 1, 6.2 | Grand Imperial, timbre Bright, touch Medium, String Res, pedal noise, Dyn Comp off, unison off | Ring Mod 8.2 / 1.4; delay mix 4.7, feedback 2.0, band-pass, FLAM feedback effect; Stage reverb 3.5 |
| Piano A (scene II) | 2, 4.7 | same, timbre Soft | same |
| Synth A | 2, 7.9 | FM (`osc_type` 1), category 1, wave 2; detune field 8.3; fine +3 ct; LP24 220 Hz, res 1.6, env amount +0.354, velocity on, KB track 2; amp A 2.5 ms, D 45 s, R 851 ms, velocity 1; filter env 39 ms / 22 s / 1.39 s; **Env To Pitch, amount 0, wheel -0.4**, velocity on, env 0.5 ms / 1.05 s / 3 ms; unison 2; glide 4.3 stored; vibrato off | Chorus 3.2 / 7.0; Amp EQ mid -3.75 dB (mid freq index 27); Stage reverb 3.6 |
| Synth B | 2, 3.4 | FM, category 4, wave 8; fine -3 ct; LP24 932 Hz, res 0; amp 2.1 ms / 3.03 s / 368 ms; Env To Pitch, wheel -0.325; unison 2; glide 4.1 stored | Chorus 5.0 / 5.0 |
| Synth C | 4, 3.7 | Analog Pulse, octave -2; LP24 5.6 kHz, res 4.9; amp 3 ms / 1.59 s / 3 ms; unison 3 | Chorus 5.0 / 5.0; EQ treble +10, mid +7 (index 116), bass -9.5 dB; Stage reverb 4.3 |
| Organ A | 3, 4.4 | B3, drawbars 74533 0005, octave -1, vibrato C1 on, percussion off, rotary on Slow, drive 2.7 | Stage reverb 2.9 |

The file matches the description given for it: ring mod piano at the bottom (zone 1), a second piano in scene II, an FM main sound with a wheel up-bend, a square-based sound on top. The description omits the organ layer in zone 3.

### 3.3 Don't Stop Believ

| Layer | Level | Sound and controls | Effects |
|---|---|---|---|
| Piano A | 6.3 | Bright Grand, timbre off, **touch Light, Dyn Comp 3, String Res on**, pedal noise on, soft release off | Chorus **5.1 / 7.2**; EQ treble **+5.5**, mid **+1.25 dB at 999 Hz**, bass **+11.5**, **drive 0**; **Hall** reverb **2.5** |
| Piano B | 0, control pedal to +0.61 of full range | White Grand, timbre Bright, touch Medium, String Res on, Dyn Comp off | Chorus 5.5 / 1.0; Amp EQ flat, on; Stage Chorale reverb 5.0 |

### 3.4 I'm Still Standing

Synth A and B use zone code 6 and synth C code 5 (all); pianos use code 5. Scene II plays Piano A alone.

| Layer | Level | Morph (wheel = control pedal) | Sound and controls | Effects |
|---|---|---|---|---|
| Piano A | 6.6 | | DigiGrand 1, touch Medium, String Res, pedal noise, Dyn Comp 1 | Chorus 5.0 / 2.4; EQ treble +2.5, bass -8.5 dB; Stage reverb 2.3 |
| Piano B | 5.9 | | Studio Grand 2, Dyn Comp 2 | EQ treble +2.5, bass -8.5; **Comp 2.2**; Stage reverb 2.3 |
| Synth A | 0 | level +0.30 | Analog Saw (category 2), octave +1; LP12 208 Hz, res 1.6, drive 0.33, env +0.58; amp 0.5 ms / 7.7 s / 1.94 s; LFO to osc pitch, amount 0; unison 3 | Vibe 1.7 / 2.5; Spring reverb 5.8 |
| Synth B | 1.2 | level +0.54, osc ctrl +0.50 | Analog Saw (wave 4); LP12 220 Hz, drive 0.33, env +0.74, velocity on; amp 6.3 ms / 45 s / 683 ms; LFO to cutoff 0.047; unison 3 | Tremolo 3.4 / 2.8; chorus 6.2 / 4.5; EQ mid -3.5, bass -3; analog delay 3.2, feedback 3.9, band-pass, Vibe effect; Stage reverb 2.1 |
| Synth C | 4.3 | cutoff +0.73 | Analog Saw; Ladder24 14 Hz (closed until the morph); amp 1.3 ms / 45 s / 340 ms; unison 3 | Chorus 3.3 / 5.9; **Comp 2.5**; Stage reverb 6.5 |

The wheel / pedal fade of the synth layers and the slight piano chorus agree with the description. "Light global compression" does not: no GLOBAL flag is set, the compressors are per layer (piano B, synth C), and a program stores no master compressor ([cbin-and-presets](../specs/cbin-and-presets.md)).

## 4. Panel values against parser and UI

The quoted panel values of the Don't Stop program all match the file. Four of them differ from a rounded display:

| Value | Stored | Quoted from the panel | `stored x 10 / 127` | Truncated to one decimal |
|---|---:|---:|---:|---:|
| Chorus rate | 66 | 5.1 | 5.197 | 5.1 |
| Chorus amount | 92 | 7.2 | 7.244 | 7.2 |
| Reverb amount | 33 | 2.5 | 2.598 | 2.5 |
| EQ mid | +1.25 dB | 1.2 | 1.25 | 1.2 |

The firmware value formatter at `0xC00D9CA4` (v1.66 `bank0_CODE.bin`, format strings `%d.%d`) maps `raw` to the display range in tenths with an integer division, which truncates. VERIFIED by reading the disassembly; that these knobs use this routine is EMPIRICAL (the four values).

| Where core shows these | Now | Hardware |
|---|---|---|
| `param_hint::Fmt::Ten` (`{:.1}`) | rounds | truncates |
| Panel hints for Mod amount and Reverb dry/wet | percent | 0.0 to 10.0 |
| Modern UI EQ labels (`{:+.0}dB`, `value.round()`) | +6, +1, +12 dB | 5.5, 1.2, 11.5 |
| Modern UI EQ knob range | ±12 dB | ±15 dB ([fx-eq-words](fx-eq-words.md)) |

Parser values (name hash, touch, Dyn Comp, String Res, reverb type, mid frequency 999 Hz) agree.

## 5. Don't Stop: the solo grand

The two mp3 are one take: a 13.55 dB gain fits one to the other with a -70 dB residual. Notes, velocities (median 96) and sustain pedal were estimated by Transkun. Bands are octaves relative to 500 Hz, 1 to 31 s, difference against the recording.

### 5.1 Band balance

| Render | 63 | 125 | 250 | 1k | 2k | 4k | 8k | 16k |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| core default (`--firmware-all` gives the same figures) | +0.4 | -0.1 | -1.1 | +0.2 | +1.5 | +1.8 | +5.5 | +5.9 |
| core `--firmware-piano-deemphasis` | +0.5 | -0.0 | -1.0 | -0.1 | +0.3 | -1.8 | -1.5 | -1.9 |

LLE against the recording, 1 to 11.5 s: 63 -12.8, 125 -7.7, 250 -4.1, 1k -0.8, 2k +1.6, 4k +4.9, 8k +9.8 (s8).

### 5.2 Velocity sensitivity

All transcribed velocities shifted, same analysis:

| Velocity shift | Render | 4k | 8k | 16k |
|---|---|---:|---:|---:|
| -20 | default | -1.9 | -4.9 | -2.7 |
| -20 | de-emphasis | -5.2 | -11.6 | -3.7 |
| 0 | default | +1.8 | +5.5 | +5.9 |
| 0 | de-emphasis | -1.8 | -1.5 | -1.9 |
| +20 | default | +3.4 | +9.8 | +16.3 |
| +20 | de-emphasis | -0.2 | +2.6 | +5.9 |

Up to 2 kHz the difference moves by less than 1.5 dB over these shifts. Above, the recording alone does not fix the filter. The independent evidence for the filter is the firmware sending it at every sound select ([piano-deemphasis](piano-deemphasis.md), VERIFIED).

### 5.3 Chorus, EQ, lows

Side over mid, 1 to 31 s:

| Band (Hz) | Recording | core + de-emphasis | same, chorus off | LLE |
|---|---:|---:|---:|---:|
| 30 to 150 | -6.0 | -5.2 | -14.1 | -1.0 |
| 150 to 500 | -2.4 | -1.9 | -5.3 | -2.4 |
| 500 to 2000 | -3.1 | -3.1 | -6.4 | -3.1 |
| 2000 to 6000 | -1.2 | -1.2 | -2.2 | -1.3 |

Harmonics of the 24 notes at or below key 35, 350 ms from each onset, against the mean of harmonics 3, 4, 6 and 8:

| Source | h1 (41 to 62 Hz) | h2 |
|---|---:|---:|
| Recording | -11.8 | +16.0 |
| core + de-emphasis | -2.6 | +15.9 |
| same, chorus off | -11.0 | +13.1 |
| same, `--legacy-mod2` | -13.3 | +12.2 |

Core's chorus lifts the lowest fundamentals by about 8 dB. The recording has the chorus width and the chorus level of h2, but not that lift. Two explanations remain and this recording cannot separate them: a high-pass near 50 Hz in the recording chain, or a difference in the low end of the chorus. The CHOR 4 delay itself is already VERIFIED against the oracle and agrees with another hardware clip ([fx-chorus-hw-clip](fx-chorus-hw-clip.md) s8).

### 5.4 Dynamics, pedal, second piano, reverb

| Item | Result |
|---|---|
| Level envelope (50 ms window) | p99 minus median: recording 6.2 dB, core 11.0 dB; p95 minus p10: 9.3 and 11.5 dB. Core's peaks on low strikes are higher. Dyn Comp off moves these by about 1 dB. The transcribed velocity, the Light touch curve and the recording chain are all possible causes: not decided |
| Piano B on the control pedal | Adding it (CC11 127) changes no band by more than 1 dB over the take and does not fit consistently better in any stretch. Whether and when the pedal moved cannot be told |
| Hall reverb 2.5 | No band moves by more than 0.2 dB with it off, and the file has no dry tail: not measurable |

## 6. So Far Away: the wheel up-bend

Three up-bends are clear in the recording (about 2.8, 35.9 and 37.2 s). The one at 37.2 s was tracked on the third harmonic of E4, against core and LLE renders of synth A and B alone with the wheel at 127. Semitones below the final pitch, time from onset (the recording's onset read from the spectrogram, about ±0.05 s):

| Time (s) | 0.2 | 0.35 | 0.55 | 0.75 | 0.95 |
|---|---:|---:|---:|---:|---:|
| Recording | -9 | -6 | -2.3 | -1.0 | -0.4 |
| core | -8.5 | -5 | -2 | -0.8 | -0.4 |
| LLE | -8.8 | -5 | -2 | -0.8 | -0.7 |

Core with the wheel at 96 is at -4 at 0.2 s, so the wheel was at or near the top.

## 7. So Far Away: FM tone

Harmonics of one E4 (329.63 Hz) against its fundamental, dB. The recording's H2 and H3 glide with the up-bend, so they belong to the synth.

| Source | H2 | H3 | H4 | H5 | H6 |
|---|---:|---:|---:|---:|---:|
| Recording, 38.0 to 38.7 s | -1 | 0 | -2 | -13 | -16 |
| Recording, 38.3 to 39.0 s | +6 | -1 | -9 | -16 | -20 |
| core default (also with `--firmware-all`) | -14 | -53 | -32 | -41 | -66 |
| core `--synth-fw-fm` | +14 | -17 | -12 | -20 | -35 |
| core `--synth-fw-fm --synth-fw-cutoff` | +16 | -11 | -2 | -9 | -23 |
| LLE (`NS4_LLE_SY_LAYERS=1`, `--synth-tap`) | +13 | -18 | -4 | -14 | -25 |

- Velocity is unknown. At 60 and 127 the default core never brings H3 above -42 dB, so velocity does not explain the gap. With `--synth-fw-fm`, H2 runs from -8 (velocity 60) to +16 (127).
- Default core's fundamental is 24 dB stronger than with `--synth-fw-fm` in the same render, so the switch also moves the balance between layers.
- The recording's window also holds drums and the chord's other notes. Read the table as "bright, like the firmware paths", not as a 1 dB fit.
- Whole program, 5 to 20 s, 1 / 2 / 4 kHz bands against the recording: default -7.9 / -9.3 / -11.6 dB; `--synth-fw-fm --synth-fw-cutoff --firmware-piano-deemphasis` -3.6 / -7.2 / -7.5 dB. The recording has added drums, so the remainder is not attributed.

## 8. The LLE as used here

| Run | Result |
|---|---|
| Solo grand on the SMP bus tap (assumed routing) | 8 kHz 10 dB over the recording: the LLE does not model the IIR accelerator, so it plays no de-emphasis ([piano-timbre-gain](piano-timbre-gain.md) s7.2). Dry, and relative to 500 Hz, it is also 3 to 8 dB under core from 45 to 90 Hz, cause not known. Its Amp EQ bass lift at 125 Hz is +4.4 dB against core's +7.7 |
| I'm Still Standing, piano A alone | Within 2.3 dB of the recording from 125 Hz to 8 kHz, 0.3 to 10 s (core within 4.2 dB) |
| Same with `--library` and `--library-second` | Both entries are logged as bound to layer A; the render has side over mid 0 dB and is up to 28 dB bright. Not used |
| FM layers | Needs the SY chip, `NS4_LLE_SY_LAYERS=1` and `--synth-tap`; pitch envelope as core (s6) |

Mixed programs were not rendered whole on the LLE. Organ and analog synth layers of So Far Away and the synth layers of Still Standing were not compared on it.

## 9. What the recordings cannot tell

| Item | Why |
|---|---|
| Velocities | Estimated by a model trained on other pianos; they set the treble and the FM brightness |
| Absolute level, master volume, any EQ or limiting after the instrument | Unknown chain, lossy mp3 |
| Piano colour, compressor, chorus and split balance of So Far Away and Still Standing | Added drums and several layers share every band; Still Standing's drums cover the whole spectrum |
| Ring mod on the bass piano | Kick drum and bass register overlap |
| Wheel and pedal positions | Only the up-bends can be read. Full CC1 / CC11 in Still Standing puts core up to 9 dB over the recording at 2 to 4 kHz: either the control was not held at the top or core's synth layers are too bright there; not decided |
| Scene changes, piano B entry, reverb and delay tails | No passage isolates them |

## Implications

Fixes worth doing, in order. None is applied here; the source files belong to other open work.

| # | Fix | Evidence | Before doing it |
|---:|---|---|---|
| 1 | Make `--synth-fw-fm` the default | s7: recording, LLE | Listening check and owner approval (D22); decide `--synth-fw-cutoff` with it |
| 2 | Truncate 0..10 values like `0xC00D9CA4`; show Mod amount and reverb amount on 0..10; EQ labels with one decimal, range ±15 dB | s4 | None |
| 3 | Make `--firmware-piano-deemphasis` the default | [piano-deemphasis](piano-deemphasis.md) (firmware), s5 (consistent) | Owner approval; a hardware note of known velocity |
| 4 | `lle_engine_run`: give the second library piano its own layer, or refuse the pair | s8 | Check the intent of `--library-second` |
| 5 | Model the SMP IIR accelerator in the LLE (de-emphasis and timbre sections) | s8 | Already open as OQ74 |

Not fixes yet: the sub-60 Hz lift (s5.3) and the taller low-note peaks (s5.4).

## Follow-ups

- One direct-output recording of the Don't Stop program with its MIDI file: it decides de-emphasis, the sub-60 Hz lift and the peak heights.
- One held FM note at a known velocity with the wheel up, no drums.
- Find why the LLE's piano is thin below 90 Hz on the bus tap.
