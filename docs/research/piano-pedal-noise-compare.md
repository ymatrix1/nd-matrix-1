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

1. Answered 2026-12-24: the owner listened to the A/B renders and keeps the current noise ("Manter o ruído atual", reported by the coordinating session). The Salamander voice stays opt-in ([D1518](../decisions/D1518-salamander-pedal-noise-voicing-is-opt-in.md)).
2. Measure a velocity-90 Salamander note to replace the third-party strike level (needs approval to download note samples).
3. Get the instrument's pedal file ([piano-pedal-noise-resonance](piano-pedal-noise-resonance.md) s6); it replaces both voicings.

## 5. A phone video of a Stage 4 (opt-in voicing `--video-pedal-noise`, [D1763](../decisions/D1763-video-pedal-noise-voicing-is-opt-in.md))

- **Checked date:** 2026-12-26.
- **Source:** one video of a Stage 4 supplied by the repository owner (third party, from a forum post): 25.8 s, phone recording, mono AAC 44.1 kHz. White Grand, PED NOISE on, pedal type set to Nord SP-2, a Kawai F10-H pedal. Kept in a scratch directory; neither the video nor its audio is committed. Measurement and fit scripts were scratch files.
- **Question:** can the pedal noise be closer to the instrument than the default and the Salamander voicing?

All numbers are **EMPIRICAL**.

### What the video holds

| Time, s | Event |
|---|---|
| 1.6 and 8.5 | The same chord (about D3 F3 A3), velocity unknown; peaks -2.9 and -0.6 dBFS |
| 4.1 to 7.9, and 16.8 | Foot presses and releases: peaks -35 to -39 dBFS, about 35 dB under the chord. About 0.15 s of faint noise comes before a press's knock |
| 20.7 and 23.1 | A thud while the pedal type is toggled on the panel, with no foot on the pedal. Peak -3.7 dBFS both times |

The two thuds agree to a fraction of a dB in level and spectrum, which suggests one stored sample (ASSUMED). Only one direction of the toggle sounds. Reading it as a pedal down at full speed is an inference: the keyboard sees the pedal value jump, and the sound rings like freed strings.

### Method

The thud was fitted with 12 decaying sinusoids driven by a 4 ms contact pulse (least squares on ten band envelopes over 2.2 s), then a noise tail and the release burst were set by hand against renders of `ns4 render-patch` on the factory White Grand. Levels are against the chord: the video's mean chord peak against a velocity-80 D3 F3 A3 in the model (held part only). A foot press is a 0.3 s CC64 ramp (the listening file uses 0.15 s); a hard press is a CC64 jump.

### Fit

Bands over the first 300 ms of the thud, dB on the video's scale:

| Hz | 30-65 | 65-105 | 105-145 | 145-200 | 200-300 | 300-500 | 500-1k | 1k-2k | 2k-5k |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Video | -30 | -17 | -19 | -26 | -33 | -41 | -44 | -49 | -56 |
| Video voicing | -28 | -19 | -22 | -25 | -34 | -47 | -49 | -52 | -56 |

| Measure | Video | Video voicing |
|---|---:|---:|
| Thud peak against the chord, dB | -2.0 | -1.8 |
| Thud level in 0 to 0.3, 0.3 to 1 and 1 to 2 s, dB | -14.4, -20.8, -29.6 | -16.1, -22.4, -31.3 |
| Foot press, first 300 ms: peak and level, dB | -37.4, -47.6 | -36.5, -50.0 |
| Release, first 300 ms: peak and level, dB | -35.8, -46.7 | -35.7, -49.0 |

With the same events the default voicing peaks 1.6 dB under the chord on a jump but is over within half a second, and about 12 dB under it on a 0.3 s ramp; the Salamander voicing sits 20 to 30 dB under.

Known misses: the start of the thud has 5 to 6 dB too little at 300 to 1000 Hz; a foot press has about 7 dB too little at 145 to 200 Hz, 6 dB too much at 200 to 300 Hz and too little at 300 to 500 Hz; the release has about 9 dB too little at 105 to 145 Hz and about 12 dB too much at 200 to 1000 Hz.

### Limits

- The phone microphone, the speakers and the room colour the spectrum.
- The phone's gain control may have bent the levels, most of all between the loud thud and the quiet foot events.
- The chord's velocity is not known; 80 is a guess that sets the whole level.
- The foot events include the pedal's own mechanical noise, so the keyboard's output there is at most what was measured.
- One take, one program (White Grand), one pedal. Other pianos may carry other pedal sounds.
- A switch pedal sends a jump, so with this voicing every press of it is the hard thud. Whether the instrument does that with a switch pedal is not known.
- The speed law between a jump and a foot is interpolated: no event in between was recorded.

### Implications

- The instrument's pedal sound, as far as this video shows, is a long low ring near 78 to 130 Hz, far louder for a jump than for a foot.
- The default stays until the owner has listened.

### Follow-ups

1. The owner compares the listening render and chooses.
2. A line recording of a Stage 4, with presses at several speeds and a chord at a known velocity, would replace the guesses above.

