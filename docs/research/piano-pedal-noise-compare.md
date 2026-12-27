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

## 5. Two videos of a Stage 4 (opt-in voicing `--video-pedal-noise`, [D1763](../decisions/D1763-video-pedal-noise-voicing-is-opt-in.md))

- **Checked date:** 2026-12-26.
- **Sources:** links, sizes and SHA-256 in [recording-sources-pedal-harpsichord](recording-sources-pedal-harpsichord.md) s1. Third party, never committed.
  - `IMG_0158.mov`: mono phone recording (White Grand). Used for the **level against a chord** only.
  - The audio and video of the Stage 4 "Triple Pedal 2" demo (Royal Grand 3D): stereo line audio with the pedal position on the display. **All three fitted sounds come from it.**
- **Also used:** the factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (link in `AGENTS.md`), 3,143,490,731 bytes, SHA-256 `287e80ddaf1725d0c59449aaa586d796eb9837e8e11910dce9d3ea4d19c55ab0`.
- **Question:** how close can a synthesis get to the instrument's pedal sounds?

All numbers are **EMPIRICAL**.

### What the demo shows

| Time, s | Pedal meter on screen | Sound | Fitted as |
|---|---|---|---|
| 261.2, 265.4, 284.4 | Empty to full within one frame | Loud thud, main partials 65 to 123 Hz | hard press (284.4) |
| 273.0, 280.0, 289.2 | Reaches full after a slow press (0.45 to 1.9 s) | Quiet, about 26 dB under the thud, main partials 109, 130, 261, 276 Hz | soft press (273.0) |
| 263.9, 268.5, 286.6 | Full to empty in about 80 ms or less | Short burst, about 8 dB under the thud | release (286.6) |
| 275.8, 281.1 | Release over about 0.14 s | About 15 dB quieter | release law |
| 290.3 | Release over 0.25 s or more | Nothing | release law |

- The soft sound's lines (130, 261, 276 Hz) are the strongest in the foot presses of the phone video, so those hold it too.
- A forum user report says all pianos share **two** pedal sounds ([piano-pedal-noise-resonance](piano-pedal-noise-resonance.md), topic 26511). This fit plays three, and a fourth is heard below. Best cross-correlation over plus or minus 12 semitones: two hard thuds 0.88, thud and release 0.65 (at +8.4 semitones), thud and soft 0.26, soft and release 0.28. So the soft sound reads as another recording than the thud; whether the release is one of the two, played at another pitch, is **not decided**.
- The narration is mono, so it cancels in `(L - R) / 2`. The windows fitted have no narration.

### Method

```bash
ffmpeg -i audio.m4a -vn -c:a pcm_s16le tp2.wav
python tools/pedal_noise_fit.py fit tp2.wav --rust crates/nord-core/src/piano/pedal_noise/video_table.rs
cargo fmt --all
ns4 render-patch "Program/Bank A/White Grand.ns4p" --backup BANK.ns4b --velocity 0 --cc 64:127@24000 --frames 96000 --video-pedal-noise --wav render.wav
python tools/pedal_noise_fit.py compare tp2.wav render.wav hard
```

For each sound and for mid and side separately: frequencies and decay times from the matrix pencil method, levels from a non-negative fit of partials and third-octave noise bands to the power spectrogram, a rise time from the recording. No phase and no sample data is kept.

The soft render is a 0.5 s CC64 ramp (16 steps from frame 24000, `--from 0.99`); the release render presses at 24000 and releases at 480000 (`--from 9.99`), so that the press no longer rings.

### Result: renders against the demo

| Sound | Mean third-octave error, mid / side, dB | Side against mid, recording / render, dB |
|---|---|---|
| Hard press | 3.0 / 3.3 | -9.2 / -9.8 |
| Soft press | 2.4 / 2.6 | -6.0 / -6.5 |
| Release | 3.3 / 2.9 | -10.2 / -8.8 |

Envelopes follow within about 6 dB, within 3 dB at most points. Largest misses: the hard press is about 11 dB short at 50 Hz in its first 0.3 s and 6 to 10 dB short at 250 to 500 Hz and above 4 kHz after 1 s.

Levels against a velocity-80 D3 F3 A3 chord in the model: hard press peak -0.2 dB and 300 ms RMS -14.2 dB (phone video -2.0 and -12.6), soft press about 26 dB under the hard one, release about 8 dB under.

### Check against a second video (not used for the fit)

Audio of a second Triple Pedal 2 video, 110 to 160 s, resampled to 44.1 kHz. Only the audio was available, so pedal positions are not known. Events were matched by normalised cross-correlation of the waveform (35 to 3000 Hz) against the fitted windows of the first demo, then the model's renders were scored against them, level matched.

| Events, s | Matches | Correlation, mid | Model render: third-octave error, mid / side, dB |
|---|---|---|---|
| 118.4, 119.6, 126.4, 138.2 | release | 0.96 (138.2: 0.49, under speech) | 3.1 to 4.1 / 5.2 to 5.3 (first three) |
| 130.5, 148.9, 150.6 | hard press | 0.89 to 0.93 | 3.6 to 5.0 / 4.6 to 6.0 |
| 117.9, 119.1, 123.7 | none of the three | 0.95 to 0.98 among themselves | not modelled |

- The same recordings play on another instrument and upload, so the hard press and the release are not artefacts of one video.
- Both also play at lower levels here (up to about 8 dB apart between events), so pedal speed likely scales them in steps this model does not have.
- The unmatched events are a **fourth sound**: partials 66, 75, 82, 93, 105 Hz, about 10 dB under the release that follows it by half a second. It reads as another quiet press (ASSUMED). It is not modelled: without the picture, the pedal speed that plays it is not known.
- The soft press of the first demo does not occur in the stretch checked.

### Limits

- The demo's audio is a compressed upload; its editor may have applied gain or limiting. A caption says 6 dB of gain was added to the pedal noise, which keeps the ratios between the pedal sounds.
- The level against a note comes from the phone video: chord velocity and notes unknown, phone microphone and gain control in it. A six-note reading of that chord would make the voicing 5 dB louder.
- One take of each sound. The demo uses Royal Grand 3D.
- A switch pedal sends a jump, so with this voicing every press is the hard one and every release the loud one.
- The blend between a hard and a soft press, and the 0.25 s damping of a press on release, are ASSUMED.

### Implications

- The instrument's pedal noise depends strongly on pedal speed: a normal foot gives a quiet sound, only a very fast pedal gives the thud.
- The default stays until the owner has listened.

### Follow-ups

1. The owner compares the listening render and chooses.
2. The picture of the second video from 2:00 to 2:40 would place the fourth sound and the in-between levels on a pedal speed.
3. A line recording of the owner's Stage 4 (a chord at a known velocity, slow and fast presses and releases, no speech) would replace the guesses above. The `.npdl` file itself would settle how many sounds there are.
