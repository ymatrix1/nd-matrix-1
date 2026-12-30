# A synth pluck stage by stage against the LLE, and the unit of the Filter Drive input

- **Checked:** 2026-12-24, OS v1.66.
- **Sources (local, never committed):** `lle_engine_run` (ARM plus SHARC cores, `--probe` on PNO core 2), `sharc-disasm` of the PNO core 2 image, `ns4 render-patch`. The program is the factory program `Smooth Lead` with layer A bits patched (`tools/lle_level_patch.py::set_bits`) to the layer below. Derived numbers only.
- **Question:** a PURE square pluck decays much faster natively than in the firmware and has almost no 2nd harmonic. Which stage does it, and can the port follow the LLE without a fitted constant?

## 1. The case

ANALOG wave 3, Unison 1, poly, LP24 knob 59, resonance 0.063, Drive 1, filter envelope amount 0.65, KB track 1, filter velocity on, filter envelope knobs A/D/R 0/37/18, amp envelope 0/57/31, reverb type 5. Keys 56, 66, 71, velocity 100 (ASSUMED). Levels are 40 ms Hann-window peaks from the note start.

## 2. Stages, one change at a time (key 66, Unison off, effects off)

| Stage | Native before | Against the LLE |
|---|---|---|
| Amp envelope | stale rate table | follows within 1 dB with `--synth-settled-rates` |
| Cutoff and filter envelope | fitted pulse factor, envelope of 8 octaves | h3 -25 against -13 dB at 20 ms; `--synth-fw-cutoff` gives h3 equal and h1 within 0.7 dB |
| Key tracking | `k / 3` semitone per semitone from note 60 | equal: cutoff coefficient `DM(0xC2925)` at keys 36, 56, 60, 66, 71, 84 and KB 1..3 within 0.01 semitone |
| Filter Drive | chip stage fed 0.4 of the chip level | h2 10 dB low; fixed here (section 3) |
| Unison 1 | voices start at spread phases | h1 -11.7 against -6.3 dB at 100 ms; `--synth-unison-sync` gives -7.3 ([synth-unison-phase](synth-unison-phase.md)) |

## 3. The unit of the drive input

The stage (PNO core 2 `0x127CEE..`) multiplies the voice buffer by a per voice word `DM(-18, I1)`, a word `DM(0xC2952)` (1.0) and the gain word, then reads the table.

| Probe, open filter, velocity 100 | Value |
|---|---|
| Buffer in front of the stage `DM(0xC1F89)` | `+-0.175` steady (peak 0.182): the `P[16]` of the pure square |
| Shaper output `DM(0xB135C)` peak at Drive 1, 2, 3 | 0.262, 0.327, 0.327: the words and the table applied to the buffer itself, so the per voice word is 1 |
| Native input of the same patch before this change | `+-0.070` = `0.175 * 1.6 * 0.25` |

The native voice carries `GAIN_PER_P16 = 1.6` (the table gain unit) times `VOICE_OSC_SCALE = 0.25` of the chip level. The port now multiplies by the inverse, 2.5, before the curve and divides after it, so the small signal level does not move. A row whose fitted gain is not the emulator's level (`p_lle::lle_level`) is corrected by their ratio (`fw_voice_drive::chip_units`). No value was fitted to audio.

## 4. Every filter type and Drive step (key 56, Unison off, no envelope, cutoff knob 59)

Level of 50 to 150 ms in dB over Drive 0 (Drive 1 / 2 / 3) and `h2 - h1` at 100 ms (Drive 0 / 1 / 2 / 3). PURE square.

| Filter | LLE level | Before | After | LLE h2 - h1 | Before | After |
|---|---|---|---|---|---|---|
| LP12 | 2.1 / 3.2 / 2.7 | 2.4 / 4.3 / 4.9 | 2.2 / 3.2 / 2.7 | -66 / -24 / -18 / -15 | -66 / -32 / -26 / -21 | -66 / -24 / -18 / -15 |
| LP24 | 2.2 / 3.5 / 3.2 | 2.4 / 4.4 / 5.0 | 2.2 / 3.5 / 3.2 | -66 / -24 / -18 / -14 | -66 / -32 / -26 / -21 | -66 / -24 / -18 / -14 |
| Ladder24 | -0.1 / 0.7 / 1.0 | 0.1 / 1.5 / 3.4 | -0.1 / 0.7 / 1.0 | -52 / -48 / -42 / -39 | -57 / -56 / -52 / -48 | -53 / -48 / -42 / -39 |
| BandPass | 2.4 / 4.0 / 4.2 | 2.5 / 4.5 / 5.3 | 2.4 / 4.0 / 4.2 | -67 / -27 / -21 / -17 | -67 / -35 / -29 / -24 | -67 / -27 / -21 / -17 |
| HighPass | 2.1 / 3.4 / 3.2 | 2.4 / 4.4 / 4.9 | 2.2 / 3.5 / 3.4 | -55 / -11 / -7 / -6 | -56 / -18 / -13 / -9 | -56 / -11 / -7 / -5 |

This closes the HighPass / BandPass 2nd harmonic gap and the Drive 3 level rise of [synth-filter-drive](synth-filter-drive.md).

Other waves, same measurement, LP24 and Ladder24:

| Wave | Result after |
|---|---|
| PURE saw (five types) | level within 0.3 dB, h2 within 1 dB |
| SHAPE triangle, SHAPE SINE | level within 0.1 dB, h2 within 1 dB (before: up to 2.6 dB, 8 dB) |
| MULTI, noise | level within 0.2 dB (little changed) |
| SUPER saw, Ladder24 | 0.0 / 1.2 / 2.6 against 0.0 / 1.3 / 2.8 (before 0.1 / 1.5 / 3.4) |
| SUPER saw, LP24 | **worse**: 2.1 / 3.6 / 3.5 against 2.4 / 4.1 / 4.4 (before 2.3 / 4.1 / 4.5). Its native wave differs from the chip with no drive as well; not traced |

## 5. The pluck with the switches

`--synth-settled-rates --synth-fw-cutoff --synth-filter-drive --synth-unison-sync --synth-unison-weights`. h1 in dB re 20 ms at 50 / 100 / 200 ms, `h2 - h1` at 20 / 50 / 100 ms.

| Render | h1 | h2 - h1 |
|---|---|---|
| Key 66, LLE | -1.8 / -6.3 / -12.3 | -27 / -25 / -29 |
| Key 66, native default | -6.2 / -14.5 / -24.6 | -78 / -79 / -79 |
| Key 66, switches | -2.2 / -7.1 / -13.1 | -27 / -25 / -28 |
| Chord, F#4 partial, LLE with reverb | -1.5 / -5.5 / -8.8 | -24 / -25 / -28 |
| Chord, native default | -6.2 / -14.5 / -25.1 | -58 / -61 / -62 |
| Chord, switches | -2.2 / -7.1 / -13.2 | -27 / -25 / -28 |

With Unison off the h1 of all three notes of the chord is within 1 dB of the LLE up to 200 ms.

## 6. Factory sweep

384 programs, one note (60, velocity 110), `--synth-filter-drive --synth-fw-cutoff --synth-unison-sync`, before against after: no failure, no NaN, no newly clipping program; 12 programs move more than 0.5 dB RMS, the largest `PineScape Synth` -5.4 and `ZigZag Arp J3` -3.6 dB (not compared with the LLE). Default renders do not move: the change is inside `--synth-filter-drive`.

## 7. FM and WAVE Drive steps (2026-12-29)

Checked at `main` `abb9d22e`, OS v1.66, release build. `tools/synth_drive_units.py`: layer A alone, its two Drive bits set to 0..3, effects off, note 60, velocity 100, 50 to 250 ms. Data [synth-drive-units-fm-wave.csv](data/synth-drive-units-fm-wave.csv). Level is dB over the same side's Drive 0 (Drive 1 / 2 / 3). `EMPIRICAL`, one run each.

| Program (layer A) | Side | Level | h2 - h1 (Drive 0 / 1 / 2 / 3) |
|---|---|---|---|
| Dreamy Syn Tines (WAVE, LP24) | LLE | 2.0 / 3.0 / 2.4 | -74 / -22.0 / -16.2 / -14.5 |
| | native | 2.1 / 3.1 / 2.6 | -74 / -22.1 / -16.1 / -14.1 |
| Dyn FM Keys (FM, LP12) | LLE | 1.9 / 2.7 / 2.0 | -13.2 / -12.1 / -10.9 / -10.7 |
| | native | 1.9 / 2.7 / 2.0 | -13.2 / -12.1 / -10.9 / -10.6 |
| FM Cloud Whl (FM, LP24) | LLE | 2.9 / 5.1 / 5.7 | -7.7 / -7.7 / -7.8 / -7.9 |
| | native | 2.4 / 4.5 / 5.1 | 15.5 / 15.3 / 15.2 / 14.8 |

- The chip unit of section 3 holds for both stages: every Drive step of the first two programs is within 0.3 dB in level and 0.4 dB in h2.
- `h3 - h1` (CSV): Dyn FM Keys within 0.1 dB at every step. Dreamy Syn Tines within 0.6 dB at Drive 1 to 3; at Drive 0, where h3 is very low (LLE -75 dB, native -55 dB), it differs by 20 dB.
- FM Cloud Whl differs by 23 dB in h2 already at Drive 0, so it is not the Drive. Its level steps are within 0.6 dB. The source difference is not traced.

```bash
W=/path/outside/the/repository  # holds vendor audio and programs: never inside the checkout
export NS4_WAVE_TABLES=OS-UPDATE-FILE NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1
uv run python tools/synth_drive_units.py --work "$W" --lle-dir DIR --out docs/research/data/synth-drive-units-fm-wave.csv \
  --program Bank_F__Dreamy_Syn_Tines --program Bank_B__Dyn_FM_Keys --program Bank_B__FM_Cloud_Whl
```

## Implications

- Candidates for the default flip: `--synth-settled-rates`, `--synth-unison-weights` (both in pull request 1314), `--synth-fw-cutoff`, `--synth-filter-drive`, `--synth-unison-sync`.
- `--synth-fw-cutoff` and `--synth-unison-sync` were not changed here; the 17 clip guard of D22 failed for the former ([synth-fw-cutoff](synth-fw-cutoff.md)) and was not re-run.

## Follow-ups

- In a chord the LLE's B4 beats less under Unison 1 than the same key alone (-11 against -18 dB at 200 ms); native follows the single key.
- SUPER on LP24 (section 4).
- Samples (unchanged). FM and WAVE drive input: section 7.
- FM Cloud Whl layer A: the FM source spectrum differs from the LLE (section 7).
- The LLE attack rises about 1 dB over the first 100 ms of a static tone; native 0.2 dB.
- No hardware recording.
