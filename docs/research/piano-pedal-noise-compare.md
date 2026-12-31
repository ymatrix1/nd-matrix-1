# Piano pedal noise: model against recordings

- **Checked date:** 2026-12-24 (core built from `a720e7c6f` plus this change, OS v1.66 factory bank).
- **Sources (downloaded locally, never committed):**
  - **Salamander Grand Piano V3** by **Alexander Holm**, [CC BY 3.0](http://creativecommons.org/licenses/by/3.0/): `Samples/pedalD1.flac`, `pedalD2.flac`, `pedalU1.flac`, `pedalU2.flac` and `Data/pedal.txt` from [sfzinstruments/SalamanderGrandPiano](https://github.com/sfzinstruments/SalamanderGrandPiano) `3382bf9` (SFZ remap by kinwie, Yamaha C5). Only measurements of these files appear here. Download approved by the repository owner on 2026-12-24.
  - The demo audio of the nine Nord Stage 4 signature sound banks, downloaded earlier with the owner's approval from `https://www.nordkeyboards.com/sounds/signature-sound-banks/<slug>/` (67 files; no new Nord download).
  - [kasper0406/piano-emulator](https://github.com/kasper0406/piano-emulator) `b7e6caf` (MIT), `docs/history/TUNING_REPORT.md` section 5: the level of `pedalD1` / `pedalU1` against a velocity-90 strike.
- **Question:** how does the synthetic sustain pedal noise ([piano-pedal-noise-synthesis](piano-pedal-noise-synthesis.md), D1424) compare with recorded pedals? What came of it: [D1518](../decisions/D1518-salamander-pedal-noise-voicing-is-opt-in.md).

Every number here is **EMPIRICAL**. The measurement scripts were scratch files and are not committed. The instrument itself was not measured: its pedal recording is still missing ([piano-pedal-noise-resonance](piano-pedal-noise-resonance.md)).

## 1. Nord demos: no usable pedal event

Searched: the start and end of all 67 files, and every stretch of 0.15 s or more that sits 35 dB under the file's loud level (10 ms windows).

| Found | Result |
|---|---|
| Silence before the first note | No event that can be measured. Faint blips at 0.1 to 0.35 s in two MP3 files (brandon-coleman `04`, `05`; spectrogram near -70 dB) |
| Repeating bumps in tails and breaks | Evenly spaced, decaying copies: read as delay repeats or played material (ASSUMED) |
| Isolated low transients in tails | Four (below). None can be attributed to a pedal |

| Demo, time | Peak, dBFS | Under the demo's peak | Length above -20 dB | Spectral centroid | L/R correlation |
|---|---:|---:|---:|---:|---:|
| danny-lopez `08.wav`, 25.06 s | -37.5 | 17.6 dB | 185 ms | 378 Hz | -0.46 |
| danny-lopez `08.wav`, 25.35 s | -48.6 | 28.7 dB | 145 ms | 361 Hz | 0.30 |
| sean-alexander `03.mp3`, 75.55 s | -41.1 | 31.8 dB | 200 ms | 425 Hz | 0.77 |
| sean-alexander `00.mp3`, 58.28 s | -34.8 | 26.7 dB | 195 ms | 275 Hz | 0.85 |

These could be a pedal, a key release sample, an effect repeat or something in the signal chain. The demo gives no way to tell, and it is not known whether the instrument that recorded it had a pedal noise file loaded. **They were not used for tuning.**

## 2. Method

| Item | Value |
|---|---|
| Model | `ns4 render-patch` of the factory White Grand (dry: every FX off), pedal events only, 8 presses; medians. "Fast" is a jump of CC64, "slow" a 0.3 s ramp |
| Recordings | The four files at the level the SFZ plays them (pedal down -20 dB, up -19 dB); the two takes of each direction |
| Onset | First sample within 30 dB of the peak |
| Level against a note | Peak against the peak of a velocity-90 note. Model: C4 reads -11.07 dBFS (C2 to C6 within 0.5 dB). Salamander: **not measured here**, only the pedal files were downloaded. The third party gives `pedalD1` = -35.8 dB against a velocity-90 strike; our file then puts that strike at -5.4 dBFS, and the same figure places `pedalU1` at -42.3 dB (they report -42.4) |
| Time profile | RMS of 50 ms windows against the loudest window |
| Spectrum | Power in bands over the first 300 ms, dB of the total; centroid is power weighted over the event down to -40 dB |

The level of a recording against a note is the SFZ author's mix choice, not a property of a piano: the raw pedal files are about 20 dB hotter than they play.

## 3. Side by side

Each cell of a model column is fast / slow. Recordings are take 1 / take 2. "Fit" is the opt-in voicing of section 4.

### Pedal down

| Measure | Model default | Salamander | Model fit |
|---|---|---|---|
| Peak against a velocity-90 note, dB | -16.6 / -27.3 | -35.8 / -41.7 | -34.8 / -41.8 |
| Peak minus RMS of the first 300 ms, dB | 16.4 / 16.1 | 10.4 / 9.7 | 11.6 / 11.3 |
| Time of the peak, ms | 11 / 58 | 44 / 74 | 45 / 117 |
| Time to -40 dB, s | 0.41 / 0.47 | 6.3 / 6.5 (end of the file) | 7.0 / 6.7 (release at 7 s) |
| Level at 0.5 s, dB | -42 / -38 | -7 / -4 | -3 / -5 |
| Level at 1 s, dB | -53 / -49 | -7 / -5 | -5 / -6 |
| Level at 2 s, dB | -74 / -70 | -10 / -8 | -7 / -7 |
| Level at 4 s, dB | silent | -13 / -12 | -12 / -12 |
| Spectral centroid, Hz | 72 / 76 | 88 / 98 | 95 / 98 |
| L/R correlation | 0.99 / 0.99 | 0.66 / 0.57 | 0.63 / 0.59 |

### Pedal up

| Measure | Model default | Salamander | Model fit |
|---|---|---|---|
| Peak against a velocity-90 note, dB | -20.2 / -27.2 | -42.3 / -48.0 | -42.5 / -47.2 |
| Peak minus RMS of the first 300 ms, dB | 18.4 / 17.9 | 12.5 / 10.2 | 13.8 / 18.3 |
| Time of the peak, ms | 4 / 33 | 140 / 257 | 47 / 557 |
| Time to -40 dB, s | 0.34 / 0.37 | 0.65 / 0.55 | 0.57 / 1.25 |
| Level at 0.3 s, dB | -37 / -31 | -10 / -4 | -5 / -5 |
| Level at 0.5 s, dB | -56 / -50 | -26 / -32 | -30 / 0 |
| Spectral centroid, Hz | 106 / 82 | 185 / 187 | 398 / 485 |
| L/R correlation | 0.98 / 0.99 | 0.45 / 0.25 | 0.65 / 0.55 |

### Bands, first 300 ms, dB of total

| Hz | 20-40 | 40-100 | 100-200 | 200-500 | 500-1k | 1k-2k | 2k+ |
|---|---:|---:|---:|---:|---:|---:|---:|
| Down, default (fast) | -7.1 | -1.4 | -11.8 | -27.6 | -37.2 | -37.1 | -34.6 |
| Down, Salamander (take 1) | -8.8 | -1.2 | -10.0 | -21.3 | -24.5 | -31.6 | -35.8 |
| Down, Salamander (take 2) | -8.8 | -1.6 | -9.0 | -15.4 | -20.4 | -26.1 | -30.0 |
| Down, fit (fast) | -8.7 | -2.3 | -7.1 | -12.3 | -21.1 | -27.7 | -32.5 |
| Up, default (fast) | -9.2 | -3.5 | -4.0 | -15.3 | -45.6 | -43.3 | -40.0 |
| Up, Salamander (take 1) | -5.1 | -6.9 | -5.1 | -10.7 | -11.5 | -16.5 | -25.7 |
| Up, Salamander (take 2) | -6.8 | -4.1 | -8.8 | -8.1 | -10.7 | -15.7 | -23.1 |
| Up, fit (fast) | -13.3 | -7.6 | -7.0 | -5.1 | -7.4 | -12.5 | -19.1 |

### What differs

| # | Default model against the recordings |
|---|---|
| 1 | Much louder against a note: about 19 dB (down, fast) and 22 dB (up, fast) above take 1. `Piano Pedal Noise Level` reaches only -6 dB |
| 2 | Pedal down is over in half a second. The recordings keep a low rumble near 100 Hz for the whole file |
| 3 | Pedal up is too short, peaks at once, and has almost nothing above 500 Hz (-40 dB or less per band, recordings -11 to -26 dB) |
| 4 | Nearly mono; the recordings (spaced microphones) are wide |

## 4. Recommended change: an opt-in voicing

`--salamander-pedal-noise` (`PianoLayer::set_salamander_pedal_noise`, off by default, not part of `--firmware-all`). The default sound does not change: its renders are byte for byte the same. The constants are in `piano/pedal_noise/voicing.rs`; they were found by a random search against the measures above.

| Parameter | Default down / up | Fit down / up |
|---|---|---|
| Knock amplitude | 1.0 / 0.70 | 0.11 / 0.057 |
| Knock delay, ms | 28 / 20 | 37 / 41 |
| Contact time, ms | 6.0 / 4.0 | 5.7 / 4.7 |
| Felt amplitude | 0.34 / 0.26 | 0.72 / 1.0 |
| Felt rise, ms | 22 / 6 | 52 / 175 |
| Felt hold, ms | 0 / 0 | 21 / 117 |
| Felt decay constant, ms | 70 / 28 | 40 / 70 |
| Stop click | 0.10 / 0.14 | 0.20 / 0.0018 |
| String send | 1.0 / 0 | 0.11 / 0 (ASSUMED, not fitted) |
| Felt band, Hz | 350 to 1800 | 80 to 630 |
| Rumble band, Hz | 45 to 95 | 30 to 86 |
| Rumble level | 0.10 | 0.70 |
| Rumble time to -60 dB, s | 3 | 27 |
| Felt and rumble filter slope | 6 dB per octave | 12 dB per octave |
| Rumble shared by both ears | none | 60 % of its power |
| Soft and sostenuto | unchanged | -20 dB (ASSUMED, no recording) |

Speed scaling (`speed.rs`) is the same in both, and is still ASSUMED: nobody knows how fast the recorded foot moved. A fast pedal was matched to take 1.

Known misses of the fit:

- Pedal up (fast) is brighter than the recordings: centroid 398 Hz against 186 Hz, about 4 to 5 dB too much from 200 Hz up, and too little under 100 Hz.
- Pedal down (fast) has about 6 dB too much at 200 to 500 Hz against the mean of the two takes.
- A slow pedal up stretches to a brush of more than a second (peak at 0.56 s).
- Very low energy under 40 Hz on pedal up is lower than in the recordings, which may hold microphone thumps.

## Implications

- The default is far from this library in level, length and pedal-up colour. That alone does not make it wrong: it was chosen by ear (D1424), and a library's mix level is a choice.
- The demos neither confirm nor reject either voicing.
- One piano, one microphone set-up, one mix. The Nord's own recording may be quite different.

## Follow-ups

1. Answered 2026-12-24: the owner listened to the A/B renders and keeps the current noise ("Keep the current noise" (translated from Portuguese), reported by the coordinating session). The Salamander voice stays opt-in ([D1518](../decisions/D1518-salamander-pedal-noise-voicing-is-opt-in.md)).
2. Measure a velocity-90 Salamander note to replace the third-party strike level (needs approval to download note samples).
3. Get the instrument's pedal file ([piano-pedal-noise-resonance](piano-pedal-noise-resonance.md) s6); it replaces both voicings.

## 5. Videos of a Stage 4 (the default voicing, [D1763](../decisions/D1763-video-pedal-noise-is-the-default.md))

- **Checked date:** 2026-12-26 and 27.
- **Sources:** links, sizes and SHA-256 in [recording-sources-pedal-harpsichord](recording-sources-pedal-harpsichord.md) s1. Third party, never committed.
  - `demo`: the Stage 4 "Triple Pedal 2" demo (Royal Grand 3D): stereo, pedal meter on screen.
  - `direct`: a second Triple Pedal 2 video: stereo line recording, no meter and the pedals out of the picture.
  - `IMG_0158.mov`: mono phone video (White Grand). Used for the **level against a chord** only.
- **Also used:** the factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (link in `AGENTS.md`), 3,143,490,731 bytes, SHA-256 `287e80ddaf1725d0c59449aaa586d796eb9837e8e11910dce9d3ea4d19c55ab0`.

All numbers are **EMPIRICAL**.

### The sounds

| Sound | Seen or heard | Fitted from |
|---|---|---|
| Hard press | `demo` 261.2, 265.4, 284.4 s (meter jumps to full within one frame); `direct` 130.5, 148.9, 150.6 s | `direct` 150.58 s for its 0.65 s, then the `demo` tail equalised to `direct` |
| Firm press | `direct` 148.9 s: a lighter fast press, without the ring at 266 Hz of the hard one | `direct` |
| Medium press | `direct` 117.9, 119.1, 123.7 s, each about half a second before a release | `direct` |
| Soft press | `demo` 273.0, 280.0, 289.2 s (slow press, 0.45 to 1.9 s, heard when the pedal arrives) | `demo` |
| Release | `demo` 263.9, 268.5, 286.6 s (80 ms or less); `direct` 118.4, 119.6, 126.4 s | `direct` |

- The two videos play the **same samples**: waveform correlation 0.96 (release) and 0.89 to 0.93 (hard press).
- The demo's hard press is distorted: against `direct` it lacks 3 to 7 dB from 50 to 400 Hz and has up to 11 dB too much from 1 to 5 kHz. A caption says gain was added. The quiet release differs by 2 dB or less up to 1.6 kHz.
- Releases over 0.14 s were about 15 dB quieter in the demo, and over 0.25 s silent.
- The narrator of `direct` (116 to 147 s, read from its captions) says there are two noises, down and release, and that a hard press brings more resonance than a soft one. A forum report also speaks of two sounds ([piano-pedal-noise-resonance](piano-pedal-noise-resonance.md), topic 26511). The waveforms of hard, medium, soft and release differ (cross-correlation of the hard press against soft 0.26); whether some are one recording filtered or re-pitched by velocity is **not decided**.
- The soft sound's lines (130, 261, 276 Hz) are the strongest in the foot presses of the phone video.

### Model

Each sound is, for mid and side separately: 160 partials `(Hz, time to -60 dB, amplitude, phase)` (80 for side) and 19 third-octave noise bands from 50 Hz to 3.2 kHz with a level at 0, 0.02, 0.06, 0.15, 0.4, 1 and 3 s, under a sixth order 2.8 kHz low pass. That is some 1200 numbers a sound. No waveform or sample is kept. The partials rise over 3 ms, and 40 % of them are kept for above 300 Hz. The noise levels are fitted through a copy of the engine's filters.

### Dark, not hissy

The owner heard the fit as "hissy and open" against a "closed, dark" recording. Measured, it was up to 26 dB over the recording above 5 kHz and 14 dB over from 1.5 to 5 kHz, which the third-octave score (bands within 40 dB of the loudest) did not see. Causes: three fitted stretches had the narrator talking over them; the noise estimate and the engine's filters leaked the rumble into the top. The score now also reports an A-weighted third-octave error (`ear`, bands within 45 dB of the loudest after weighting).

### Method

```bash
ffmpeg -i audio.m4a -vn -ar 44100 -c:a pcm_s16le demo.wav
ffmpeg -i audio.webm -vn -ar 44100 -c:a pcm_s16le direct.wav
python tools/pedal_noise_fit.py fit demo.wav direct.wav --rust crates/nord-core/src/piano/pedal_noise/video_table.rs
uv run --with torch python tools/pedal_noise_refine.py demo.wav direct.wav --table crates/nord-core/src/piano/pedal_noise/video_table.rs
cargo fmt --all
python tools/pedal_noise_fit.py floor demo.wav direct.wav
ns4 render-patch "Program/Bank A/White Grand.ns4p" --backup BANK.ns4b --note 0 --velocity 1 --cc 64:127@24000 --frames 144000 --wav render.wav
python tools/pedal_noise_fit.py compare demo.wav direct.wav render.wav hard
```

`render-patch` needs a note: MIDI note 0 is held, below the piano's range, and silent, so only the pedal is heard. The other renders: medium, an 11-step CC64 ramp 480 frames apart from frame 24000 (`--from 0.55`); soft, 16 steps 1600 frames apart (`--from 0.99`); release, CC64 127 at 24000 and 0 at 480000 (`--from 9.99`).

Fitted stretches the narrator talks over (123.69, 126.44 and 130.48 s) are not used. Partials come from the matrix pencil method in seven bands up to 2.1 kHz, three passes on what is left, a joint least-squares fit and stepwise pruning (`tools/pedal_noise_model.py`). No partial may decay slower than 1.5 times the whole sound, so none comes back after the stretch it was fitted on. The noise bands give what the partials leave. The distances are in `tools/pedal_noise_score.py`.

**Refinement** (`tools/pedal_noise_refine.py`, needs PyTorch): every number of the table is then moved by gradient descent until the log magnitude spectra over time (windows of 256, 1024 and 4096 samples at 11,025 Hz, A-weighted) match the fit target, with the energy of each third octave as a second term (one take's spectrum is jagged, and matching its log bin by bin leaves noise short). The table keeps its shape and size. The held-out numbers are below.

**Held out** (no fit sees them): hard press `demo` 261.262 s (equalised as the fitted one), medium `direct` 119.05 s, soft `demo` 279.956 s, release `direct` 118.39 s.

### The loud release

The first A/B was wrong: it placed the events at other times than the recording's and compared the release after a slammed pedal with the quiet release. In `direct`, that release (149.685 and 151.39 s) is **louder than the press before it**, about 16 dB over the quiet release. It is a fifth sound, fitted on 151.39 and scored on 149.685.

### Floor: one real play against another

| Sound | Third-octave mean, mid / side, dB | STFT distance, mid / side, dB | Waveform residual, mid / side, dB |
|---|---|---|---|
| Hard press | 0.1 / 0.2 | 0.8 / 1.6 | -28.7 / -23.0 |
| Medium press | 1.5 / 1.5 | 3.4 / 5.2 | -11.7 / -6.8 |
| Soft press | 0.1 / 0.3 | 4.2 / 4.9 | -14.9 / -9.4 |
| Release | 5.7 / 1.4 | 3.0 / 4.3 | -14.5 / -9.8 |

The medium and release plays overlap the sound before them, which raises their floor.

### Held-out plays: the fitted sound against a play it never saw

| Sound | `ear` mean, mid / side, dB | Third-octave mean, mid / side, dB |
|---|---|---|
| Hard press | 0.9 / 3.1 | 0.9 / 1.5 |
| Medium press | 2.0 / 1.7 | 1.8 / 1.9 |
| Loud release | 0.9 / 0.9 | 0.8 / 0.9 |
| Quiet release | 3.6 / 1.3 | 4.1 / 1.4 |
| Soft press | 6.6 / 8.5 | 4.6 / 6.5 |

The soft press exists only in the demo, whose hiss above 3.2 kHz the model now leaves out; that is most of its number.

### The clean stretches, engine against recording

The same event times as `direct`, one gain for everything, mid channel:

| Time, s | Event | Level, recording / render, dB | Third-octave mean, dB |
|---|---|---|---|
| 117.89 | medium press | -42.8 / -43.2 | 0.7 |
| 118.39 | quiet release | -38.4 / -37.0 | 2.2 |
| 119.09 | medium press | -44.8 / -43.2 | 1.2 |
| 119.58 | quiet release | -37.0 / -37.2 | 2.5 |
| 148.87 | firm press (fitted on this take) | -34.1 / -34.5 | 0.5 |
| 149.69 | loud release | -26.7 / -26.3 | 0.7 |
| 150.58 | hard press (its own start is fitted) | -27.8 / -28.1 | 0.8 |
| 151.39 | loud release | -28.6 / -28.9 | 2.3 |

The pedal moves of this comparison are 90 ms (medium), 55 ms (firm), a jump (hard and loud release) and 40 ms (quiet release), each ending at the event time.

**The hard press takes its tone from the more open take.** The owner heard the second hard press as "drier" than the recording. The two hard takes of `direct` differ: at 800 to 1600 Hz the render was 7 to 8 dB under the take at 150.58 s and about 5 dB over the one at 148.87 s, because the fit averaged them. The hard press now uses 150.58 s only, and 148.87 s is the firm press. Its start is that take itself, not the demo equalised: the demo's click is about 8 dB weaker at 1.2 to 3 kHz. After that the render is within 1.3 dB of the take from 40 to 1600 Hz past the first 80 ms, and within 3.2 dB in every band.

**Inaudible it is not claimed to be.** The model has one strength of hard press, and the string lines above 400 Hz are partly noise.

### After a release

The owner heard the release as lacking the recording's rub of felt on the low strings. The release sounds match their own takes, but the press before them rang on underneath (t60 2.5 s, from one hard press) where the recording falls quiet above 300 Hz: up to 15 dB over, 100 to 400 ms after the release. Band levels in windows over the four releases of `direct` (118.39, 119.58, 149.685, 151.39 s), render against recording:

| Damping of the press, t60 | Mean error, dB | Largest, dB |
|---|---|---|
| 2.5 s | 2.2 | 15.3 |
| 1.0 s | 1.6 | 9.6 |
| 0.4 s (used) | 1.4 | 8.3 |
| 0.15 s | 1.4 | 8.3 |

The friction itself is not modelled: partials and steady noise give its spectrum, not its grain.

### Limits

- Compressed uploads. `direct` has no added gain that we know of, but its mix is not known either.
- The level against a note comes from the phone video: chord velocity and notes unknown, phone microphone and gain control in it. A six-note reading of that chord would make the voicing 5 dB louder.
- **The pedal travel of the medium press is ASSUMED** (90 ms, between hard and soft): `direct` does not show the pedal.
- A few takes of each sound. Two piano sounds at most; whether the pedal samples differ by piano is not known.
- A switch pedal sends a jump, so with the default voicing every press is the hard one and every release the loud one. `--classic-pedal-noise` restores the sound before D1763.
- The blend between neighbouring presses is ASSUMED.
- Louder releases than the fitted one, over a ringing hard press (`direct` 149.7 and 151.4 s), are not modelled.

### Follow-ups

1. Answered 2026-12-28: the owner heard the A/B renders and asked for the fit to be the default (D1763). They had noted a hiss at the release in the recording; nothing was fitted for it on its own.
2. The owner still hears some highs missing and keeps the sound as it is for now (2026-12-28). The model has no noise above 3.2 kHz and a 2.8 kHz low pass, because `direct` holds only its floor up there; a recording with a wider band would settle what belongs there.
3. Open: `tools/pedal_noise_refine.py` fits against noise templates whose level includes the low pass in the normalisation, so they are 1.4 dB (2.5 kHz band) and 6.9 dB (3.2 kHz band) louder than the engine plays them, and the table is that much short there. Fixing it needs a refit, which changes the sound the owner approved. The owner chose to leave it for now and improve it later (2026-12-31, as relayed by the coordinating session; bean `ns4-pnhf`).
4. A line recording of the owner's Stage 4 with no speech and the pedal in view (or CC64 logged over MIDI), a chord at a known velocity, would settle the travel of each sound and the level.
