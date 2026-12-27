# Forum program and recording pairs: pad filter law, Hall tail and unison width

- **Checked:** 2026-12-26. Core built from `main` at `3332c278`; `lle_engine_run` (OS v1.66, firmware routing, velocity 90, no wheel, no aftertouch).
- **Sources (local, never committed):** `.ns4p` programs and 320 kbps MP3s of a real Stage 4 from Nord User Forum threads 26468, 26465 (three pairs) and 26030, downloaded and supplied by the owner; OS v1.66 update file; factory backup v1.66. Derived numbers only; no audio, program or note list is tracked.
- **Question:** what do these pairs say about `ns4-fcg1`, `ns4-vkfv`, `ns4-96r4`, `ns4-om1b` and the HighPass layer of the `Damals` lead?

No default, constant or engine code changed. Every number is `EMPIRICAL`: one recording per program, notes read by hand from spectra, throwaway scripts (not tracked).

## 1. Short answer

| Item | Result | Strength |
|---|---|---|
| Filter law, LP12 pad (`ns4-fcg1`) | The hardware agrees with the LLE and with `--synth-filter-law 1.0`; the core default is far brighter | **Good** for this one layer |
| Hall tail (`ns4-vkfv`) | Recording decays at 6 to 7 dB/s, core default 9.5, engine reverb 14, LLE 14 (suspect) | Medium |
| Unison width (`ns4-om1b`) | With unison on the core is 3 to 3.5 dB wider than off, towards the recording | Medium for on against off; level not measured |
| Filter Drive (`ns4-96r4`) | Not testable on these pairs | none |
| HighPass lead | Neither core nor LLE matches; aftertouch is unknown | none |

## 2. Pairing

| Program | Check by render | Used |
|---|---|---|
| 26468 `ParisProlog` | key 83 gives the first note and its partials | yes |
| 26465 `Damals-pd-lead` | keys 38, 45, 50 give the drone's partials; key 65 gives the held lead. The recording is about **50 cents under** concert pitch | yes |
| 26465 `Damals1-2`, `Damals3` | not confirmed: the sounds move with the mod wheel, sample and hold or an arpeggiator | no |
| 26030 `PMWondrfulXmas_W` | the chord at 2.0 s is closest to its own program (4.7 dB in third octaves, next best 6.4), which is weak | no |

Splits matter: in `Damals-pd-lead` keys under 53 play only the pad layer (C), which therefore sounds alone for the first 5 s.

## 3. Pad drone: filter law

Layer C: sine wave with oscillator control, LP12 at 277 Hz, Unison 3, amp drive, Mod 2, delay, Hall. Recording 1.5 to 5.5 s; renders of the three keys alone, 1 to 4 s. Each harmonic in dB against the fundamental, averaged over time. The figure is the mean absolute difference from the recording over harmonics 2 to 12.

| Render | D#3 series | A#3 series |
|---|---:|---:|
| **LLE** | **2.6** | **2.0** |
| core `--synth-filter-law 1.0` | 5.2 | 1.9 |
| core `--synth-filter-law 1.0 --synth-fw-env-law` | 7.6 | 3.3 |
| core `--synth-fw-env-law` | 17.3 | 16.7 |
| core `--synth-fw-fm --synth-unison-sync --synth-filter-drive --synth-lfo-unipolar --synth-stage3 --synth-fw-cutoff` | 7.6 | 3.3 |
| core, unison off | 16.1 | 14.7 |
| core default | 16.9 | 15.8 |
| core `--synth-filter-drive` | 16.9 | 15.8 |

Harmonics 2 to 6 of the D#3 series: recording -5, -19, -23, -37, -33; LLE -2, -15, -23, -38, -33; default +1, -10, -11, -21, -11.

- The default LP12 type factor (1.4, `synth/p_type.rs`) lets through harmonics the instrument does not have. The chip factor 1.0 does not.
- The program morphs this cutoff **up** with the mod wheel. A moved wheel would make the recording brighter, so it cannot explain the default being brighter.
- Layer C also has a filter envelope (amount 0.35), so the two envelope-law rows are given above. They do not change the answer.
- The [17-clip run](pc-bean-items.md) s1 goes the other way on six LP12 and LP24 clips, so factor 1.0 alone does not explain the instrument on every program.
- This is the opposite of the clips of [D121](../decisions/D121-the-synth-filter-chain-links-are-measured-the-type-is-an.md), which prefer the fitted factors. It covers one LP12 layer, not the other types, waves or the envelope. The flip stays the owner's decision ([D1712](../decisions/D1712-filter-law-and-env-law-stay-opt-in.md)).

## 4. Hall tail (`ParisProlog`)

Level in 300 Hz to 4 kHz after the last release. The recording's release time (62.2 s) is read by eye; the slope is fitted from 1 to 5 s after it. Renders: keys 83, 82, 75 held 4 s.

| Source | dB/s |
|---|---:|
| Recording, last release | -7.1 |
| Recording, first phrase (0.8 to 2.8 s after) | -5.7 |
| Core default (and with `--synth-filter-drive`, `--synth-filter-law 1.0`) | -9.3 to -9.5 |
| Core `--engine-reverb` | -13.8 |
| LLE | -14.4 |

- The core default (firmware reverb) is the closest, and still short of the recording.
- The notes differ (the recording releases five), and a sustain pedal or aftertouch cannot be seen in audio.
- **The LLE figure is not trusted:** its run with `--fx-reverb off` decays slower (-9.3) than the run with Hall, and the second FX core reports silent output. The cause was not traced.
- This is the clean raw type 4 tail that [web-recordings-piano-fx](web-recordings-piano-fx.md) s3 did not have. The `Xmas` recording ends while still playing, so it adds nothing for Stage.

## 5. Unison width

Side over mid energy in dB (nearer zero is wider).

| Passage | Recording | Core default | Core `--legacy-synth-stage-unison` | LLE |
|---|---:|---:|---:|---:|
| `Damals` drone | -1.3 | -4.9 | -7.9 | -5.4 |
| `ParisProlog` 6 to 9 s | -5.0 | -5.4 | -8.6 | -5.1 |

Unison on (the default) is right in direction and close to the LLE. The drone stays 3.6 dB narrower than the hardware. There is no Unison 0 take, so nothing here reads the unison **level**, and neither wave is Super Saw.

## 6. Filter Drive and the HighPass lead

- `--synth-filter-drive` changes a held chord of `Damals3` by 0.5 dB on average in third octaves (1.5 dB at most), and `Damals1-2` by 0.1 dB. The pairs are not confirmed, so no comparison.
- In `Damals-pd-lead` the Drive 1 layer plays only together with the HighPass layer, and both morph their oscillator control with aftertouch (0.45 and 0.68).
- That lead (held F#4, 9 to 14 s) differs from the recording by about 7 dB per harmonic in the core (all switches) and 7.5 dB in the LLE. Harmonic 2 is -14 dB on the recording, -1 to +4 in the renders. With aftertouch unknown this says nothing about the HighPass.

## Implications

- One hardware layer backs factor 1.0 for LP12 where the older clips did not. A pad with a low cutoff and no moving controls is the clip to ask for.
- The Hall tail gap is smaller than the Stage gap measured before, and in the same direction.

## Follow-ups

- Trace why the LLE's Hall run decays faster than its dry run.
- Ask for takes with the wheel and aftertouch at rest, or with a note of what was moved.
- Repeat s3 on the factory programs with an LP12 pad against the LLE.
