# Lo-Fi, Supreme Horns, Spitfire Quintet and Symphobia demos against the core and the LLE

- **Checked:** 2026-12-26, two passes.
  - First (core only): `main` at `4c90019c`, no Nord OS update file, built-in fallbacks. Sections 3 and 4, [data/collection-demos.csv](data/collection-demos.csv).
  - Second (core and LLE): `main` at `9db6c209`, OS v1.66 update loaded in the core and unpacked for the LLE (`ns4 inspect --verify --unpack`, all checksums OK). Section 5, [data/collection-demos-lle.csv](data/collection-demos-lle.csv). Its full-window core renders reproduce the first pass at 2.25 to 9 kHz on the soft horns and Spitfire Soft.
- **Sources (downloaded to a directory outside the repository, deleted afterwards):**
  - Pages `https://www.nordkeyboards.com/sounds/sound-collections/{lo-fi-collection,supreme-horns,spitfire-string-quintet,symphobia}/`.
  - Demo audio linked there: 7 WAVs (Lo-Fi), 24, 10 and 16 MP3s.
  - The Nord Stage 4 download of each page (`/wt/api/main/v1/download/sample_instruments/20/collection/{2353,2288,2072,359}/`). Lo-Fi: 32 programs, 12 `.npno`, 39 `.nsmp4`. The other three: sample instruments only (24, 10, 16), **no programs**.
  - Download approved by the repository owner. The second pass fetched the same demos and bundles again, plus the vendor OS v1.66 update, under the owner's standing rule for the downloads `AGENTS.md` describes.
- **Question:** what do these demos show about the core, and is each difference a port gap (core against LLE) or something neither model has?
- **Data:** derived numbers only.

Every number is **EMPIRICAL**: notes estimated from audio, unknown demo processing. No constant was changed or fitted.

## 1. Limits, read first

| Limit | Effect |
|---|---|
| The LLE plays sample velocity; the demos' velocities are unknown and fixed at 80 | The split between "port gap" and "neither model" moves with that velocity (section 5.2) |
| LLE runs are 6 s from the window start, except the rows named in section 5.1 | Other parts of a window were not compared with the LLE |
| No transcriber (Transkun was not installed: the download was not approved). Notes come from `tools/demo_salience.py`, a multi-pitch salience estimator for mixed windows (the trackers in `tools/demo_notes.py` and the templates of [signature bank demos](signature-bank-demos.md) were not tried) | Colour depends on the notes. Velocity is fixed at 80. Level, attack, release and tail are not compared |
| Lo-Fi demos are produced tracks: drums, and several programs | Only drum-free intro and outro windows are used. Which program plays in a window is read from the demo title |
| Horns and strings demos have no program | Each sample is played by an init synth program (made from a Lo-Fi program: one sample layer, filter and effects off, release 300 ms). The demos' own settings, processing and sample version are unknown (Symphobia previews are named 3.0, the samples 4.1) |

`match` is the median per-frame correlation of the semitone spectra of render and demo. `chance` is the same with the demo rotated by half the window. A row whose `match` is near `chance` cannot be read.

## 2. Method

1. `python3 tools/demo_salience.py <demo> <start> <end> notes.json` for each window.
2. One `*.pair.json` per window, then `python3 tools/score.py run --out OUT --pairs DIR` ([score-tool](score-tool.md)). `colour` is the mean third-octave gap with loudness removed; `low`, `mid`, `high`, `air` are signed core minus demo over 25 to 225, 225 to 2250, 2250 to 9000 and 9000 to 18000 Hz. `air` 0.0 can mean that no band counted.
3. The Lo-Fi split programs hold a second sample layer that only the top keys trigger. Note 100 is added for the whole window in `Lofi guitar`, `Lofi Ep 1` and `Lofi piano 3` (**ASSUMED**: the player pressed one such key). Without it those three read 8 to 19 dB dark at 2.25 to 9 kHz; with it, -3 to +8 dB.
4. In the core, velocity 30 and 127 give identical metrics for the horn and string samples tried: the init program has no velocity route. So the fixed velocity does not move the core's numbers. It does move the LLE's (section 5.2).

## 3. Sample instruments

| Collection | Demos compared | Colour gap min / median / max (dB) | Width, core minus demo (dB) |
|---|---:|---|---|
| Supreme Horns | 24 of 24 | 1.7 / 3.4 / 7.2 | -1.5 to +1.9 |
| Spitfire String Quintet | 9 of 10 | 0.9 / 1.7 / 3.8 | -1.8 to +0.5 |
| Symphobia | 16 of 16 | 1.1 / 2.4 / 3.4 | -4.6 to +1.7 |

Semitone content and stereo width mostly follow the demos, so sample decoding and key zones show no gross fault (fine tuning was not measured). `XSoft` of the quintet has no sample of that name in the download. The horn chance level reaches 0.70 on the short articulations, so their `match` of 0.8 says less than a string row.

| Difference (core against demo) | Rows | Port gap or neither model (section 5) |
|---|---|---|
| Core brighter at 2.25 to 9 kHz (+6 to +12 dB) on the soft horns | Classic MrcSoft and Soft, Soul Soft, Modern Soft | **Both.** Port gap +3 to +7 dB; the LLE is still 3 to 7 dB brighter than the demo |
| Core brighter above 9 kHz (+13 to +22 dB) on the soft horns | Same | **Mostly port gap** (core +11 to +15 dB over the LLE) |
| Core brighter above 9 kHz (+8 to +16 dB) on the plain and Fp horns | The 8 plain and Fp rows | **Port gap** (core +12 to +16 dB over the LLE). MP3 coding limits what 9 kHz and up can say |
| Core darker (-8 dB at 2.25 to 9 kHz) | Spitfire Soft | **Neither model** (LLE -10 dB, first 24 s) |
| Core narrower by 4.6 to 5.6 dB | Symphobia FastAtk Cls (the Amb twin is -1.5) | **Neither model** (LLE within 0.1 dB of the core) |

## 4. Lo-Fi programs

| Program (window) | Readable | Colour (dB) | What differs (first pass) | Port gap or neither model |
|---|---|---:|---|---|
| Lofi Ep 1 (in, out) | yes | 3.4, 4.7 | **Width: core 6.3 to 6.4 dB narrower.** Above 9 kHz -12 to -13 dB | **Width: neither model.** Timbre differs between core and LLE, core closer to the demo (5.3) |
| Lofi guitar (in, out) | weak (match 0.6) | 3.5, 3.9 | With note 100, +6 to +8 dB at 2.25 to 9 kHz | Port gap at 2.25 to 9 kHz (+9.5 dB over the LLE); weak row |
| Lofi piano 3 (in, out) | no: match near chance | 4.2, 4.8 | Core narrower by 3.5 to 4.3 dB, not trusted | |
| Lofi studykeys 2 (in, out) | yes | 4.8, 7.7 | Out window: core -18 dB at 2.25 to 9 kHz and -8 dB at 225 to 2250 Hz. In window: -0.3 dB at 225 to 2250 Hz | Core and LLE agree over 6 s (colour 1.2). The -18 dB of the 10 s window was not compared |
| Dusty Saw (in) | yes | 4.9 | Core -6 dB at 225 to 2250 Hz | Core and LLE agree (colour 1.5): neither model, or the pedal position |
| Cassette Synth 3 (in), 1 (out) | yes | 3.5, 4.5 | Core -5 and -10 dB at 2.25 to 9 kHz. Pedal 64 narrows the second to -6 dB | 1: mostly neither model. 3: not attributable (LLE limit `synth_amp_model`) |
| Grandpas trumpet (out) | yes | 4.6 | Core -8 dB below 225 Hz | Below 225 Hz neither model. At 2.25 to 9 kHz port gap (-7 dB), core closer to the demo |
| Gramophone orch (out, 3.5 s) | no: chance 0.73 | 3.2 | | |

The other 23 programs of the bundle have no demo.

## 5. Core against the LLE

`lle_engine_run` through `lle_full_census.run_oracle`, with the same estimated notes, a `--sample` load **with `--sample-sty`**, and `--mixed-piano` for the Lo-Fi programs. The drivers were not committed. Gaps are computed as in section 2 on the three pairs core/demo, LLE/demo and core/LLE.

### 5.1 Results

| Rows | Core against LLE | Against the demo |
|---|---|---|
| Spitfire Quintet, 9 rows (6 s) | colour 0.7 to 1.9 dB, width within 0.5 dB | Core and LLE sit about equally far from the demo |
| Symphobia, 16 rows (6 s) | colour 0.2 to 2.8 dB, 2.25 to 9 kHz -2.3 to +2.7 dB, width within 1.0 dB | Same |
| Supreme Horns, 24 rows (6 s) | colour 2.0 to 5.2 dB. **Core brighter at 2.25 to 9 kHz (+1.7 to +8.7 dB) and above 9 kHz (+10 to +17 dB).** 225 to 2250 Hz within 2.1 dB, width within 1.4 dB | Above 9 kHz the LLE is closer to the demo on 15 of 24 rows; on the 8 Marcato and Staccato rows and Sweet Soft the core is closer |

Soft horns over the full window (7.5 to 17 s), 2.25 to 9 kHz in dB:

| Row | Core - demo | LLE - demo | Core - LLE |
|---|---:|---:|---:|
| Classic MrcSoft | +12.0 | +5.6 | +6.5 |
| Classic Soft | +10.7 | +6.2 | +4.1 |
| Soul Soft | +9.7 | +6.6 | +2.8 |
| Modern Soft | +6.4 | +2.7 | +3.2 |
| Sweet Soft | -2.6 | -2.3 | -0.2 |

Sweet Soft reads -11.4 and -13.1 dB over its first 6 s, with core and LLE 1.7 dB apart: a change in the demo that neither model follows.

**Spitfire Soft** (first 24 s): core - demo -7.5 dB, LLE - demo -9.6 dB, core - LLE +2.0 dB, colour 1.0 dB. The demo gets much brighter than both from about 6 s to 22 s.

The 47 s LLE render of that row **broke at about 26 s**: the output turns into flat-spectrum noise with stretches of silence, while the run reports `rc 0`. Not diagnosed. Figures taken over the whole render are not used. Every other render, up to 17 s, was checked in 2 s steps and shows no such break; 6 s renders were not checked this way.

### 5.2 The port gap on the horns is sample velocity

One note (key 60), level of each band relative to the total, in dB, as 2.25 to 4.5 / 4.5 to 9 / 9 to 18 kHz. The core is the same at every velocity.

| Sample | Core | LLE v40 | LLE v80 | LLE v127 |
|---|---|---|---|---|
| Horns Classic | -9 / -21 / -37 | -21 / -43 / -67 | -12 / -29 / -51 | -9 / -21 / -37 |
| Horns Classic Soft | -27 / -45 / -46 | -33 / -61 / -70 | -27 / -49 / -56 | -24 / -41 / -44 |
| Horns Soul Soft | -24 / -44 / -48 | -31 / -59 / -71 | -25 / -47 / -58 | -22 / -40 / -46 |
| Quintet | -11 / -30 / -46 | -14 / -33 / -48 | not run | -11 / -29 / -46 |
| Quintet Soft | -15 / -35 / -48 | -18 / -37 / -49 | not run | -15 / -35 / -48 |

- The LLE filters by velocity from the sample's `\0sty` tables, which the program filter (off) has no part in. The core reads the sample as if played near the top of that range ([sample-style-chunk](sample-style-chunk.md) describes the velocity blend; [synth-engine](../specs/synth-engine.md) says the engine does not model those fields).
- This is **not fixed here**. It is the largest port gap these demos expose.
- The demos' velocities are unknown. At a lower velocity than 80 the LLE would come closer to the soft horn demos, so the "neither model" share in 5.1 is not established.

### 5.3 Lo-Fi (6 s; Ep 1 also over the full window)

| Width, side minus mid (dB) | Demo | Core | LLE |
|---|---:|---:|---:|
| Ep 1 in / out | -5.9 / -6.2 | -12.2 / -12.6 | -12.2 / -12.9 |
| Cassette Synth 3 | -4.7 | -5.1 | +0.4 |
| Dusty Saw | -3.7 | -1.7 | +2.0 |
| studykeys 2 in | -1.1 | -0.6 | +3.5 |
| guitar in | -0.8 | -0.8 | +1.9 |

- **Ep 1 width is in neither model.**
- On the other four rows the LLE is wider than the core by 2.7 to 5.5 dB, and the core is closer to the demo.
- Ep 1 timbre: core - LLE is +5.5 / +11.3 dB at 2.25 to 9 kHz and -7.0 / -6.2 dB below 225 Hz. The LLE is farther from the demo than the core in both bands.
- The LLE piano in a mixed program is a stand-in (`--mixed-piano`), so none of these Lo-Fi gaps is fixed from it.

### 5.4 The LLE needs `--sample-sty`

Without it the LLE sample tables stay zero: on the soft sample rows tried, core minus LLE then reads +5 to +12 dB at 2.25 to 9 kHz and up to +24 dB above 9 kHz, against +1 to +9 and up to +17 dB with it. `tools/lle_full_census.py` passes `--sample` alone, so LLE figures it produces for sample programs should not be read as timbre references.

## 6. Fixed here

`score.py` gave pairs that differ only in `flags`, `start_s`, `window_s`, `backup` or `lle` the same row id, so they rendered to one WAV file. The id now covers them (`test_pairs_that_differ_only_in_flags_or_windows_get_their_own_id`).

No engine change. The velocity gap (5.2) is confirmed by the LLE but needs a port of the `\0sty` velocity fields, which is not a small fix.

## Implications

1. Sample velocity timbre is missing from the core. It affects sample programs whose sample has these fields, most on the horns among those tried.
2. Spitfire Soft's brightness, `Lofi Ep 1`'s width and Symphobia FastAtk Cls's width are in neither model, so they need hardware or a known demo setup.
3. Sample instrument previews are a weak reference: no program, unknown velocity, and lossy. Lossless recordings with a known program and MIDI would settle more than all 50.

## Follow-ups

- Ported 2026-12-27: the sample `\0sty` velocity low-pass ([sample-vel-filter](sample-vel-filter.md)). The demos were not rendered again.
- Pass `--sample-sty` for sample rows in `lle_full_census.py` and rerun the committed sample results.
- Find why a long `lle_engine_run` sample render breaks after about 26 s (Spitfire Soft).
- Rerun the Lo-Fi windows with Transkun notes.
