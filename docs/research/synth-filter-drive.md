# Synth Filter Drive: the stage after the filter

- **Checked:** 2026-12-23, OS v1.66.
- **Sources (local, never committed):** full-machine run `lle_engine_run` with the factory program `80s Sci-Fi` and copies differing only in the two Drive bits; `sharc-disasm` of the PNO core 2 image; ARM emulation of `Edt_Syn_kFltDrive` and the sender at `0xC01CCF84`.
- **Question:** where does the firmware apply Filter Drive 0..3 (bean `ns4-96r4`, 80 factory programs)?

## Findings

| Fact | Evidence |
|---|---|
| Drive is not in strip word 1: that word is the filter type stage plus a global byte | disassembly of `0xC01CCF84`; the live edit changes no word in the ARM emulation |
| The recall stores Drive in the ARM strip (`+0x78`) | write watch at `0xC0017C0C` |
| Drive 0..3 arrives as `DM(0xE002A/B)` = gain and `DM(0xE002C/D)` = level (voice 0; stride `0x3E`) | `--dump-msgs` of the four copies: nothing else differs in the words to ORG and PNO core 2 |
| PNO core 2 reads them at pc `0x127CEE`, `0x127D13`, `0x127D7B`, `0x127D9F`: gain, table lookup with linear interpolation, oversampled | `--rwatch`, disassembly |
| For Ladder24 the table is at `DM(0xC06DF)`, a soft, asymmetric saturator, slope about 2.73 at zero | 129 probed words |
| Every other filter type has its own words and table: the voice setup at pc `0x120C20..0x120C67` picks `DM(0xC06DF)` for the stage `0x12549D` and `DM(0xB02E8)` otherwise, and `DM(0xC08E0)` = `-1, 0, 1` when the flag word `DM(0xE002E)` is 0 | disassembly; `--rwatch` at `0xE0126..` |

| Drive | gain | level | small-signal gain (`gain * level * 2.73`) |
|---|---|---|---|
| 0 | 0.9 | 0.46 | 1.13 |
| 1 | 1.5 | 0.28 | 1.15 |
| 2 | 2.5 | 0.20 | 1.37 |
| 3 | 4.0 | 0.16 | 1.75 |

The table above is Ladder24. LP12, LP24, HighPass and BandPass share the other set (the same factory-style program with the filter type and Drive changed, `--dump-msgs`):

| Drive | gain | level | flag | table | small-signal gain |
|---|---|---|---|---|---|
| 0 | 0.5 | 2.0 | 0 | `-1, 0, 1` | 1 (exact bypass) |
| 1 | 0.85 | 1.0 | 1 | `0xB02E8` | 1.33 |
| 2 | 1.8 | 0.6 | 1 | `0xB02E8` | 1.69 |
| 3 | 3.0 | 0.4 | 1 | `0xB02E8` | 1.88 |

The table at `DM(0xB02E8)` (index `floor(512 x)`, 1025 words, slope 1.568 at zero) is strongly asymmetric: the positive side stops near 0.31, the negative side reaches -1. Its fit is `a tanh(b1 u + .. + b5 u^5)` per side, max error 0.0052 of full scale. Since 2026-12-28 a test compares both fits with every word of the tables in the image (`the_fitted_curves_stay_close_to_every_word_of_the_image_tables`; other types 0.00522, Ladder24 0.00246; OS v1.66 update file).

The Ladder24 curve fit is `a tanh(b1 u + b2 u^2 + b3 u^3)` per side, max error 0.0025 of full scale (`synth/fw_voice_drive.rs`). The table is not copied (D128).

The same loop is where the amp gain multiplies the voice, before the table, with Drive 0 too ([synth-voice-output-stage](synth-voice-output-stage.md)).

## Port (opt-in `--synth-filter-drive`)

`y = level * T(gain * x)` on the filter output **times the amp envelope and key velocity**, before the layer level, strip chain only. The first port applied the stage before the envelope (ASSUMED); the audio below refutes that.

## Audio comparison with the LLE

Six single-layer factory programs, each re-saved with Drive 0, 1, 2, 3 (nothing else changed), effects off, one note C4 velocity 100, ticks 1500 to 9500. LLE as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md); native with the switch. Level of the held note in dB relative to Drive 0 (Drive 1 / 2 / 3); "release" is Drive 3 over Drive 0 in 5 ms windows more than 10 dB under the peak (EMPIRICAL, one run each).

| Program | Filter | LLE | Native | LLE release | Native release |
|---|---|---|---|---|---|
| 80s Sci-Fi | Ladder24 | +0.1 / +1.4 / +3.1 | +0.1 / +1.4 / +3.2 | +3.7 | +3.7 |
| Classic Syn Bass | Ladder24 | -0.0 / +1.1 / +2.2 | +0.0 / +1.2 / +2.4 | +3.8 | +3.8 |
| Crunch Synth | LP12 | +1.9 / +2.8 / +2.0 | +0.0 / +1.3 / +2.8 | +5.0 to +5.5 | +3.8 |
| Burning Lead | LP24 | +1.1 / +0.8 / -1.3 | -2.4 / -4.5 / -6.1 | few windows | few windows |
| Scream Lead AT | Ladder24 | -4.3 / -7.2 / -9.2 | +0.0 / +1.3 / +2.8 | +3.6 to +3.8 | +3.8 |
| Dramatic Opening | Ladder24 | -0.3 / +0.0 / -0.2 | +0.1 / +1.6 / +3.8 | not compared | not compared |

- **Order (VERIFIED, run):** in the LLE the Drive 3 to Drive 0 ratio returns to the small-signal value (`1.75 / 1.13`, +3.8 dB) as the note decays, so the envelope acts before the stage. On `Scream Lead AT`, saturated at full level, re-saving with amp velocity setting 3 and playing velocity 30 moves the ratio from -9.2 to -6.6 dB (Drive 3 level unchanged): velocity acts before it. Layer level `0.2` leaves the ratio at -9.2 dB: the layer level acts after it.
- **Level word (VERIFIED, run):** those -4.3 / -7.2 / -9.2 dB are `20 log10` of the level words over `0.46`, to 0.1 dB.
- Where the steps differ, the level reaching the stage differs: `Scream Lead AT` is a SUPER wave whose default stand-in is far from the chip (mean band gap 36 dB with or without the switch), `Dramatic Opening` renders 34 dB low natively, and the SHAPE programs are louder or quieter at the stage than in the chip. None of this is the drive stage's own law.
- The table and the bullets above were measured with the first port, which used the Ladder24 words on every type. With it, `Burning Lead` at Drive 0 moves away from the LLE spectrum (mean band gap 8.5 to 14.3 dB) and at Drive 3 toward it (26.5 to 5.4 dB).

## Re-run (2026-12-26)

`Scream Lead AT` with effects off (`lle_engine_run --fx-routing firmware --master-clock --wav`, C4, level 0.23 to 0.33 s after the onset). The LLE now zero-extends no short word, and the program no longer saturates the stage: the -4.3 / -7.2 / -9.2 dB row above is not reproduced.

| Case | Drive 1 / 2 / 3 over Drive 0, dB |
|---|---|
| Velocity 100 | +0.05 / +1.35 / +2.94 held; +3.8 at 5 ms windows 0.36 to 0.40 s |
| Amp velocity setting 3, velocity 30 | Drive 3: +3.77 |
| Layer level 25, velocity setting 3 kept as stored | Drive 3: +2.95 |

The order (envelope and velocity before the stage, layer level after) holds.

## Filter types, one program (2026-12-23)

The pluck program of [synth-pluck-hardware-vs-lle-drive-envelope](synth-pluck-hardware-vs-lle-drive-envelope.md), LP24 knob 59, Unison off, with the filter type and Drive changed; key 56, velocity 100. Level of the first 8 to 28 ms in dB over Drive 0 (Drive 1 / 2 / 3), and 2nd harmonic over fundamental at Drive 0 / 1 / 2 / 3 (20 ms window, EMPIRICAL, one run each).

| Filter | LLE level | Native level | LLE h2 - h1 | Native h2 - h1 |
|---|---|---|---|---|
| LP12 | +2.2 / +3.4 / +3.2 | +2.4 / +4.4 / +5.0 | -47 / -41 / -36 / -33 | -49 / -40 / -36 / -32 |
| LP24 | +2.2 / +3.4 / +3.2 | +2.4 / +4.3 / +4.9 | -47 / -39 / -33 / -30 | -50 / -36 / -31 / -26 |
| HighPass | +2.4 / +4.3 / +4.9 | +2.5 / +4.5 / +5.3 | -19 / +22 / +23 / +25 | -23 / -1 / +4 / +7 |
| BandPass | +2.4 / +4.2 / +5.6 | +2.5 / +4.5 / +5.3 | -35 / -7 / 0 / +2 | -43 / -23 / -18 / -14 |
| Ladder24 | -0.1 / +0.7 / +1.0 | +0.1 / +1.5 / +3.5 | -47 / -47 / -47 / -47 | -50 / -49 / -49 / -48 |

LP12 and LP24 follow the LLE within 1.8 dB in level and 4 dB in the 2nd harmonic. HighPass and BandPass levels follow within 0.4 dB, but at Drive 1 to 3 the LLE has 16 to 23 dB more 2nd harmonic relative to the fundamental: the native filter output or the scale into the table differs there. At high Drive the native level rises more than the LLE (LP, Ladder24).

This table is the state of 2026-12-23, before the stage input was fed in chip units. The 2nd harmonic gap is closed (next section).

### Re-check of the HighPass / BandPass gap (2026-12-26)

`main` at `9cdbb32f`. One factory layer patched to PURE square, Unison off, cutoff knob 59, no resonance, envelope or tracking, key 56; h2 - h1 in dB over 80 to 180 ms (EMPIRICAL, one run each). Drive 0 / 1 / 2 / 3.

| Filter | LLE | Native, `main` default | `--synth-filter-drive` | plus `--synth-filter-law 1.0` |
|---|---|---|---|---|
| LP12 | -89 / -24 / -18 / -15 | -89 at every step | -89 / -25 / -18 / -15 | -89 / -24 / -18 / -15 |
| LP24 | -89 / -25 / -18 / -14 | -89 at every step | -89 / -26 / -19 / -15 | -89 / -25 / -18 / -14 |
| HighPass | -76 / -9 / -5 / -4 | -80 at every step | -80 / -12 / -8 / -6 | -77 / -9 / -5 / -4 |
| BandPass | -89 / -27 / -21 / -17 | -88 at every step | -88 / -28 / -22 / -18 | -88 / -27 / -21 / -16 |

The 16 to 23 dB gap above came from the first port and is closed by the stage input unit ([synth-pluck-drive-units](synth-pluck-drive-units.md)): nothing is left to port. The default has no Drive harmonics until `--synth-filter-drive` is on by default (pull request 1595).

## Re-run of the HighPass and BandPass 2nd harmonic (2026-12-27)

`main` `a2d52f47`, v1.66 images, default options (Filter Drive on since D1595). The program is the factory "Smooth Lead" with layer A patched (`tools/lle_level_patch.py`): ANALOG PURE square, OSC CTRL 0, Unison off, poly, cutoff knob 59, resonance 8, KB track off, amp envelope 0 / 127 / 20, no velocity, LFO, vibrato or effects; filter type and Drive changed. Key 56, velocity 100. LLE: `lle_engine_run --fx-routing firmware --master-clock`; native: `lle_census_native`. EMPIRICAL, one run each.

Static (filter envelope amount 0): `h2 - h1` in dB, 40 ms Hann window at 100 ms.

| Filter | LLE, Drive 0 / 1 / 2 / 3 | Native, Drive 0 / 1 / 2 / 3 |
|---|---|---|
| LP24 | -65.7 / -23.8 / -17.4 / -14.0 | -65.6 / -23.9 / -17.3 / -14.0 |
| HighPass | -52.4 / -9.5 / -5.7 / -4.6 | -53.1 / -9.8 / -5.7 / -4.0 |
| BandPass | -65.1 / -28.3 / -22.0 / -18.0 | -64.8 / -28.4 / -22.3 / -18.1 |

Level over Drive 0 agrees within 0.3 dB. Control: with `--legacy-synth-filter-drive` the native 2nd harmonic stays at the Drive 0 value.

Pluck (filter envelope amount 83, A / D / R 0 / 37 / 18, KB track 1, filter velocity on, amp envelope 0 / 57 / 31). The fundamental is far down in the HighPass stopband during the sweep, so the 2nd harmonic is compared alone: native minus LLE in dB minus the run's constant 16.5 dB level offset, 20 ms Hann windows from 15 / 60 / 120 ms after the onset, Drive 1 to 3.

| Filter | Default | `--synth-fw-cutoff` |
|---|---|---|
| HighPass | +3.6 to +4.0 / +0.9 to +1.1 / -0.6 to -0.4 | -3.9 to -3.6 / -0.6 to -0.3 / -0.8 to -0.6 |
| BandPass | +3.8 to +4.0 / +1.3 to +1.8 / -1.3 to +0.6 | +3.0 to +3.3 / +1.2 to +1.6 / +1.2 to +3.3 |

No window shows the native core 16 to 23 dB weaker. Follows from [synth-pluck-drive-units](synth-pluck-drive-units.md) (D1448). Not traced: the HighPass fundamental in the pluck attack differs also at Drive 0, where the stage is bypassed. No hardware recording.

## Factory use

Programs with a sounding synth layer: 278, with 554 layers. Drive 1 to 3: **77 programs, 106 layers** (Drive 1: 75, 2: 19, 3: 12 layers). Measured with the first port (Ladder24 words on every type), not re-run: every strip-chain layer changed, and in every fourth factory program, pianos muted, all 72 with a synth layer changed, -0.3 to +4.4 dB RMS (median +1.0), no NaN, Inf or new clipping. Default `render_hash` unchanged.

## Implications

A default flip changes every strip-chain Ladder24 layer, because the chip runs that stage at Drive 0 too. On the other filter types only Drive 1 to 3 change the level or spectrum (Drive 0 is a bypass).

## Follow-ups

- The comparison of the six programs above ran with the Ladder24 words on every type; its LP12 and LP24 rows are not re-run with the per-type words.
- Closed by [synth-pluck-drive-units](synth-pluck-drive-units.md) (the stage input was 0.4 of the chip level): the HighPass and BandPass 2nd harmonic gap and the level rise of LP and Ladder24 at Drive 3.
- ASSUMED: the filter output (in chip units since [synth-pluck-drive-units](synth-pluck-drive-units.md)) has the chip's polarity (the DC offset sign matches on LP24), and the engine's voice gain and filter type factor act after the stage.
- Not done: comparison with hardware, the chip's oversampling filters.
- The second table next to it (`DM(0xC02DE)`) is the Ladder24 shaper.

## The level of `80s Sci-Fi` and `Statement Syn Bs` (2026-12-30)

- **Checked:** `main` at `ec51e5550`, OS v1.66, release build, `NS4_WAVE_TABLES` set. LLE `lle_engine_run --fx-routing firmware --fx-reverb off --master-clock`, note 48, velocity 100; native `ns4 render-patch` (program effects on), RMS 0.1 to 0.25 s after the key. One run each (EMPIRICAL). The figures are native minus LLE in dB; only differences between rows of one program mean anything. Data: [synth-filter-drive-level.csv](data/synth-filter-drive-level.csv). The variants are the factory program converted to JSON, one layer field changed, and converted back.
- **Question:** bean `ns4-fdr4`: with the drive stage (default) the two programs read about 6 dB over the level pattern, without it they do not.

| `80s Sci-Fi` / `Statement Syn Bs` | Native minus LLE | The same without the Ladder24 makeup gain |
|---|---:|---:|
| Ladder24, resonance 0 | 16.4 / 16.1 | 16.4 / 16.1 |
| Ladder24, stored resonance (0.48 / 0.57) | 16.8 / 16.8 | 11.8 / 10.9 |
| Ladder24, resonance 0.8 | 17.5 / 18.4 | 12.6 / 13.5 |
| Filter off | 16.2 / 15.9 | |

- **The makeup gain is right.** With it the difference stays near its resonance 0 value up to the stored resonance (within 0.7 dB); without it the chip pulls ahead by about 5 dB ([synth-ladder-makeup](synth-ladder-makeup.md)).
- **The excess is not the filter's or the drive's.** With the filter off the two programs already read 16.2 and 15.9 dB, and `--legacy-synth-filter-drive` at resonance 0 reads 15.6 and 15.4. The legacy path looked right at the stored resonance because its missing makeup gain cancels that excess.
- The source of the excess is in front of the filter and was not traced.
- At resonance 0.8 Drive 3 reads 1.4 to 2.0 dB under Drive 0 (the peak shape above knob 79, already open).

## Drive with the filter off (2026-12-30)

Same setup, the filter switched off, Drive 0 to 3, on Ladder24 and LP12. Data: [synth-filter-drive-off-lle.csv](data/synth-filter-drive-off-lle.csv).

- **EMPIRICAL (LLE runs, no committed command):** the LLE output is byte identical for Drive 0, 1, 2 and 3, and for either filter type. So in these runs the chip does not apply Drive with the filter off. To repeat: the Setup above, with `filter_on` false and `filter_drive` 0, 1/3, 2/3 and 1 in the converted program, then compare the four WAVs.
- The default engine also reads 0.00 dB. `--synth-drive-filter-off` moves the level by -0.9 to +3.2 dB, so the LLE **refutes** it. It should not become a default, and could be removed. The switch is unchanged here; its doc comment in `synth/mod.rs`, which other open pull requests edit, still says `ASSUMED`.

