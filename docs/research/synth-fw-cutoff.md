# Synth filter cutoff: what is still empirical in the default path, and the firmware path as one switch

- **Checked:** 2026-12-23
- **Sources (local, never committed):** full LLE machine (`lle_engine_run`, ARM plus DSP images of OS v1.66), `crates/nord-core/src/synth/{strip_map,p_table,p_type,fw_knob_words,fw_cutoff_env}.rs`, factory bank. Committed data is derived numbers only: [data/synth-fw-cutoff-lle.csv](data/synth-fw-cutoff-lle.csv).
- **Question:** which parts of the default cutoff path (knob, cutoff word, envelope amount, coefficient) are not from the firmware, per filter type, and does the firmware path agree with the LLE?

## 1. Default strip chain, stage by stage

| Stage | Default | Tag | Firmware |
|---|---|---|---|
| Knob to Hz | panel display table | VERIFIED as a display | corner `13.75 Hz * 2^(knob / 12)`, which is that display (s3) |
| Hz to cutoff word and back | inverse of the **idle** ramp (`strip_map.rs`), saturates at 10.9 kHz | ASSUMED | ARM writes `(knob - 52) << 24`; no round trip (D490) |
| Factor per waveform row | `p_table.rs` `cutoff_scale` | EMPIRICAL | no such word found |
| Factor per filter type | `p_type.rs` | EMPIRICAL | no such word ([synth-filter-links](synth-filter-links.md) s1) |
| Envelope amount | `2^(amount * 8 * level)` octaves | EMPIRICAL | 1 semitone per knob step, 127 at full amount (D200, D236) |
| LFO on cutoff | `128 amount lfo` semitones | depth VERIFIED (D207) | same |
| Key tracking | 0, 1/3, 2/3, 1 semitone per semitone from note 60 | VERIFIED (D102) | same |
| Resonance to table position | `knob / 127`, smoothed | VERIFIED (D317) | same |
| Envelope rate tables | stale sweep | stale (D210) | `--synth-settled-rates` |

Per filter type:

| Type | Stage run | Fitted type factor | SUPER wave 0 total | Still open beside the factor |
|---|---|---|---|---|
| LP12 | `Lp2` | 1.4 | 0.45 x 1.4 = 0.63 | |
| LP24 | `Lp4` | 1.0 | 0.45 x 4.4 = 1.98 | `Lp4` as the hardware 24 dB stage |
| Ladder24 | `Ladder` (default ladder law) | dropped by the ladder law | 0.45 | stage rate against the host rate (D337) |
| BP | `Bp4` | 1.4 | 0.63 | |
| HP | `Hp4` | 1.0 | 0.45 | |

Row factors (`cutoff_scale`): saw 0.85, pulse 0.85 (ASSUMED from saw), SHAPE 1.75, SHAPE SINE 3.0, MULTI 2.0, SUPER wave 0 0.45, SUPER 1 to 4 2.2, noise 1.0. Total factor on the display Hz ranges from 0.63 (SUPER wave 0, LP12) to 4.2 (SHAPE SINE, LP12).

## 2. The switch

`SynthLayer::fw_cutoff` (default on since [D9999](../decisions/D9999-synth-fw-cutoff-default.md), `--legacy-synth-fw-cutoff` opts out; sections 4 to 6 were written while it was opt-in), strip chain only:

1. static corner from the firmware word of the stored knob, unclipped on the static term (`fw_cutoff_ratio`), `R` clipped at 1.99 after the whole product;
2. envelope in semitones (`fw_env_cutoff_hz`), LFO in semitones on top of the word, key tracking unchanged;
3. row, type and SUPER LP24 factors at 1.

It does not change envelope times: `--synth-settled-rates` stays a separate switch. Stage models, resonance and P gain stay as they are.

## 3. LLE check

Full machine, note 60, the common cutoff word `DM(0xE02E9)` and strip word 3 set by `--dsp-message` to `(knob - 52) << 24` on ORG and PNO core 2, `R` read at `DM(0xC2925)` after the key on; `fc = 2F atan(R) / pi` with `2F = 86,804.69 Hz`.

| Knob | `R` | LLE corner (Hz) | `13.75 * 2^(knob / 12)` |
|---|---|---|---|
| 28 | 0.002508 | 69.3 | 69.3 |
| 52 | 0.010032 | 277.2 | 277.2 |
| 80 | 0.050597 | 1396.8 | 1396.9 |
| 104 | 0.205019 | 5587.4 | 5587.7 |
| 116 | 0.428029 | 11174.8 | 11175.3 |

Both chips give the same words; error -0.1 cent. Test `the_fw_cutoff_base_equals_the_lle_corner`. The LLE run checks the **static** corner only; the envelope, LFO and key terms rest on the ORG core 2 oracle rows of D102, D200, D207 and D236.

Reproduce (one knob; `WORD` is `(knob - 52) << 24`):

```bash
target/release/lle_engine_run --dir IMG --runs 1 --ticks 9000 --master-clock --synth-tap \
  --note-on 4000:60:100 \
  --dsp-message 3000:2:1:0x28B80BA4:WORD --dsp-message 3000:2:1:0x28B8000C:WORD \
  --dsp-message 3000:2:2:0x28B80BA4:WORD --dsp-message 3000:2:2:0x28B8000C:WORD \
  --probe org2:0xC2925:1 --probe pno2:0xC2925:1
```

## 3b. Why the guard fails: what was checked

| Candidate | Check | Result |
|---|---|---|
| Stage per filter type | ARM recall of Silk Pad and Mega Line (`tools/arm_synth_filter_probe.py`): strip word 1 | `0x1253BD` (LP12, 2 pole) on all strips: the native stage |
| Cutoff word scale | LLE, knob 77 word | `R = 0.04254` = 1174 Hz, equals `13.75 * 2^(77/12)` |
| Recalled common word 0 (-24 / -12 semitones on Mega Line) | LLE, three values | does not move `R` |
| Key tracking note | LLE, programs recalled from the EEPROM, three notes | **mis-wired**: the voice word carries the layer octave ([data/synth-fw-cutoff-keytrack-lle.csv](data/synth-fw-cutoff-keytrack-lle.csv)); the port used the key only. Fixed |

The LLE delivers no strip parameter words at recall (the program's cutoff, envelope and tracking words stay at the image defaults), so the R rows above use the image default of full tracking, and no program audio was compared.

The octave fix does not explain the two large losses: Silk Pad is at octave 0, and on Mega Line it raises only layer A (tracking 1/3) by 4 semitones. The two move in opposite directions because the removed factor was below 1 on the pad (0.63) and far above 1 on Mega Line. With the factors gone the static corner is the firmware word's; what made the hardware match need them is **not found**. Untested candidates: oscillator spectrum (Osc Ctrl and shape laws), Filter Drive (Mega Line has Drive 1, default off), and the envelope level of the pad.

## 3c. Silk Pad against the LLE with the program words injected (corrected)

The first version of this section said the LLE is far brighter than the port and filters differently. **That was a measurement error.** The recall stream carries neither resonance nor Osc Ctrl, so the LLE ran the image values, and no velocity word was injected, so the LLE ran the full envelope (`g = 128`) against native at velocity 100.

| Word | Value the LLE ran before | Silk Pad |
|---|---|---|
| Resonance, common word 7 (`DM(0xE02EF)`) | table position 64.0 | knob 13 (position 13.1) |
| Osc Ctrl, common word 6 (`DM(0xE02EE)`) | 0.0 (knob 63.5) | knob 44 |
| Filter envelope velocity | full | velocity 100 scales the amount by `g / 128` |

Setup: core 2 stream from `tools/arm_dsp_capture.py`, plus `synth_env_trace.program_words` and `voice_words`, run through `synth_e2e_oracle.run_oracle` with and without the filter stage; native `synth_e2e_native`, note 60. Velocity 127 is the native setting that matches the LLE envelope depth.

**Cutoff index** (semitones, `synth_env_trace.py report`): envelope peak 97.00 LLE, 97.02 native firmware law, 86.28 native default; end of the 0.5 s hold 88.69, 86.68, 78.47.

**Filter.** Filtered minus unfiltered, harmonics 1, 2, 3, 4, 6, 8, 12, 16, 20 of note 60, in dB:

| Window | LLE, program resonance | Native `--synth-fw-cutoff`, velocity 127 |
|---|---|---|
| 0.07 to 0.17 s | 0 0 0 0 -1 -1 -3 -6 -9 | 0 0 0 0 -1 -1 -4 -6 -9 |
| 0.35 to 0.45 s | 0 0 0 -1 -1 -3 -6 -10 -14 | 0 0 0 -1 -2 -3 -7 -12 -15 |

**Whole voice.** Centroid and 3 to 8 kHz share over 0.15 to 0.45 s, third-octave error over the whole hold:

| Render | Centroid | 3 to 8 kHz share | Error against the LLE |
|---|---|---|---|
| LLE, image resonance and Osc Ctrl | 971 Hz | -14.3 dB | |
| LLE, program resonance and Osc Ctrl | 405 Hz | -24.2 dB | |
| Native default, velocity 127 | 305 Hz | -42.4 dB | 14.0 dB |
| Native `--synth-fw-cutoff`, velocity 127 | 357 Hz | -27.2 dB | 5.4 dB |
| Native `--synth-fw-cutoff`, velocity 100 | 328 Hz | -34.7 dB | 9.6 dB |

- The port's cutoff and filter response follow the LLE. **No port change follows from this.**
- The remaining gap is small next to the default's. The oscillator part is looked at in s3d.
- The hardware clip is darker than this LLE render and was not compared with it. The velocity and settings behind the clip were not established here, so the clip result stays unexplained.

The native rows of the whole-voice table also summed the program's three unison voices, while the LLE tap is one voice (s3d).

**Mega Line: no conclusion.** It has three layers and only layer A got the words; after the key the measured channel reads 52 + 12 semitones, not layer A's 77, so the measurement is of a voice without them.

## 3d. SUPER oscillator of Silk Pad against the LLE: nothing to port

Stage `0x121D6D` (strip word 0), filter replaced by the null stage, one voice on both sides, LFO off (common word 8 = 0; native `--unison 0 --no-lfo`), Osc Ctrl set on both (`--osc-ctrl`), note 60, **4 s hold**. A 0.3 s window depends on the start phases of the eight saws and gave non-monotonic differences.

Harmonics 2 to 8 relative to harmonic 1 (dB, energy around each harmonic):

| Osc Ctrl knob | LLE | Native |
|---|---|---|
| 0 | -7 -10 -15 -16 -17 -18 -20 | -9 -12 -18 -18 -18 -22 -21 |
| 44 (Silk Pad) | -6 -10 -12 -14 -16 -17 -18 | -6 -10 -13 -14 -16 -18 -19 |
| 96 | -6 -10 -12 -14 -16 -17 -18 | -6 -10 -12 -14 -16 -17 -18 |
| 127 | -6 -10 -12 -14 -16 -17 -19 | -6 -10 -12 -14 -16 -17 -19 |

Band energy at knob 44, relative to the 200 to 330 Hz band:

| Band | LLE | Native |
|---|---|---|
| 0.2 to 2 kHz | 1.8 | 1.6 |
| 2 to 5 kHz | -11.1 | -11.8 |
| 5 to 10 kHz | -16.7 | -18.8 |
| 10 to 20 kHz | -21.9 | -28.6 |

- The default native render and `--synth-fw-osc-ctrl` are identical here, so the knob law is the same; the 720 Hz of an earlier run came from the LFO law of the switch, which was not compared.
- Above 10 kHz native has 7 dB less. The LLE tap is the voice record at 86.8 kHz, before any rate conversion, so this is not evidence of a port error. Not isolated.
- At knob 0 harmonics differ by up to 4 dB (all eight saws at one frequency, so start phases decide).
- Levels were not compared (one channel record against the layer output).

## 4. Hardware clips (17-clip D22 guard)

Run outside the build container and posted on PR 1296, head `0934c328` (before the LFO clip-order fix `1fba0ad55`, not re-run since). Lower is better.

| Build | Mean | Against default | Clips whose render changes |
|---|---|---|---|
| default | 3.5047 | | |
| `fw-cutoff` | 4.1959 | **+0.691** (worse) | 11 |
| `settled` | 3.5865 | +0.082 | 10 |
| `fw-cutoff+settled` | 4.2329 | +0.728 | 11 |

| Clip | Default | fw cutoff | Settled | Both |
|---|---|---|---|---|
| `pad_silk` | 1.71 | 7.05 | 1.81 | 7.16 |
| `mega_line` | 2.91 | 6.47 | 2.91 | 6.47 |
| `sweep_12db` | 1.65 | 2.62 | 2.52 | 2.98 |
| `lead_smooth` | 0.69 | 1.47 | 0.71 | 1.67 |
| `horizon_whl` | 1.43 | 2.05 | 1.50 | 1.94 |
| `sci_fi_80s` | 1.88 | 2.30 | 1.81 | 2.36 |
| `leaky_stabs` | 1.47 | 1.87 | 1.58 | 1.96 |
| `phat_3osc` | 2.55 | 2.71 | 2.55 | 2.71 |
| `lead_crunch` | 2.41 | 2.14 | 2.39 | 2.14 |
| `filter_bank` | 2.85 | 2.70 | 2.85 | 2.69 |
| `sine_pluck` | 8.28 | 8.20 | 8.59 | 8.13 |

The switch fails the guard and stays opt-in. It does not remove the `settled-rates` loss on `sweep_12db` (both on: 2.98, worse than either alone). `pad_silk` turns much brighter (brilliance +2.2 to +15.4 dB) and `mega_line` much darker (-1.9 to -13.8 dB); both lose a fitted factor far from 1 (0.63 and above 2).

To repeat:

```bash
python tools/synth_validate.py run --video PartA.webm --backup factory.ns4b --workdir W --ag-dir DIR \
  --variants strip+st+tbl+kl,fw-cutoff,settled,fw-cutoff+settled --out fw_cutoff_guard.json
python tools/synth_validate.py summary fw_cutoff_guard.json
```

## 5. Factory bank

`program_sweep`, 384 programs, `default` render, with and without the switch: 217 programs change, no NaN, no Inf, no program goes silent. RMS moves by more than 0.01 dB on 185: -12.49 to +9.77 dB, mean +0.11. Largest: Unclocked Pad -12.5, Mirror Image Pad -5.6, PineScape Synth -4.6, Daft Lead +5.0, Short Chords +9.8. Clipped samples go up on three programs: Digi Heaven 11 to 14, Ice Pad 0 to 1, Lush Synth Str 0 to 34 (of 96,000 frames). These are level changes, not clip scores: they say the switch is audible, not that it is closer to the hardware.

## 6. Whole factory bank against the LLE (2026-12-30)

- **Checked:** `main` at `3f0b53363`, OS v1.66, release build, `NS4_WAVE_TABLES` set; oracle `NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`. Note 60, velocity 100, one run each (EMPIRICAL). Data: [data/synth-fw-cutoff-bank.csv](data/synth-fw-cutoff-bank.csv).
- **Set:** the 199 of 384 programs whose native render changes with the switch (397 oracle runs, none failed). Level is relative to the 10.3 dB median dry gap. "Closer" and "further" use the effects-on (`wet_*`) columns only: per program, the sum over level, colour, tail and width of how far each gap is past its limit (3 / 4 / 10 / 10 dB), in units of that limit; a program moves when that sum changes by more than 0.1. The CSV reproduces the counts when the difference is rounded to 6 places (a change of exactly 0.1 does not count; counting it gives 67 closer and 12 further).

| | Default | `--synth-fw-cutoff` |
|---|---:|---:|
| Median score | 1.40 | 1.17 |
| Score 1 or under | 61 | 86 |
| Score 3 or over | 18 | 11 |

59 programs are closer and 11 further.

### 6.1 The 11 that are further

| Program | Added excess | What moves (effects on) | With every synth filter off (dry, level / colour) |
|---|---:|---|---|
| Rich FM Pad Whl | 0.79 | colour 5.6 to 7.8, level -3.3 to -4.0 | each FM layer alone is closer with the switch ([synth-unison-census](synth-unison-census.md) s3) |
| 70s CP Strings (WAVE) | 0.35 | colour 13.6 to 15.0 | +5.1 / 9.2: most of the colour gap is there without the filter |
| Space Drama II | 0.23 | colour 3.7 to 4.5 | -2.0 / 3.7 |
| Stereo AnaStr II (SAMPLES) | 0.16 | colour 4.5 to 5.1 | +1.5 / 5.5 |
| Sidechain String | 0.12 | level +4.2 to +4.4 | +4.9 / 3.1 |
| Widthh | 0.13 | level +4.2 to +4.6 | +5.7 / 2.3 |
| Hera Pad Whl | 0.14 | level +5.5 to +6.3, colour 4.5 to 0.6 | +6.0 / 4.0 |
| Ice Pad | 0.19 | level +4.7 to +5.2 | +5.0 / 3.7 |
| Digi Keys Pad | 0.20 | level -4.7 to -5.3 | +1.3 / 4.1 (-1.1 with the filters on: the filter moves the level by 2.4 dB before the switch) |
| Marimba Pad Whl | 0.13 | level -4.6 to -5.0 | -4.0 / 7.2 |
| Rudiments | 0.13 | level -4.0 to -4.4 | -1.4 / 2.9 (-1.5 with the filters on) |

On most of the 11 the level gap is already there with every synth filter off, so it belongs to the source or the effects; `Digi Keys Pad` is the exception. The switch moves the levels by tenths of a dB, which counts only because the program is past the 3 dB limit. No fault of the port was isolated (on `Digi Keys Pad` the filter path was not traced further) and nothing was changed.

### 6.2 Why it is still opt-in

The owner listened to the switch and chose to leave it off ([opt-in-default-audit](opt-in-default-audit.md), [opt-in-remaining](opt-in-remaining.md): "owner veto; reopen only on request"). D2026 keeps a change vetoed by ear opt-in, so only the owner can reopen it: a guard run or a trace alone does not.

[D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md) does not allow the flip:

| Condition | State |
|---|---|
| A change the owner vetoed by ear stays opt-in | vetoed |
| A change that makes a hardware clip worse stays opt-in | the 17-clip guard fails (s4, D1296) |
| Algorithm and mapping `VERIFIED` | met on the default path: knob corner (s3), envelope semitones (`FW_ENV_SEMITONES_PER_KNOB`), key tracking, and the LFO range of [synth-lfo-output](synth-lfo-output.md) (the default, `--synth-lfo-unipolar`). `FW_LFO_OUTPUT_FULL` is used only by `--legacy-synth-lfo-unipolar` |
| No program worse without an explanation and a fix | the 11 above are explained, not fixed |

What would unblock it, all of:

1. The owner reopening the question.
2. A 17-clip guard run that does not get worse, or the owner's decision that the guard cannot judge it ([synth-fw-cutoff-clips](synth-fw-cutoff-clips.md)).

## 7. Default (2027-01-01)

The owner approved the flip ([D9999](../decisions/D9999-synth-fw-cutoff-default.md)), which ends the veto of s6.2. The clip guard was not run again.

## Implications

- The firmware cutoff path scored worse on the clips (s4). It is the default since s7.
- Update 2026-12-26: the cutoff port follows the LLE on the clip programs; why the clips still prefer the default is in [synth-fw-cutoff-clips](synth-fw-cutoff-clips.md).
- The fitted factors are not explained. The static corner matches the LLE, so the hypothesis is that they compensate something outside it (stage, oscillator spectrum, `R` in the other stages, envelope); not tested. Fitting them again would not be evidence.

## Follow-ups

- Compare the `pad_silk` hardware clip with the LLE render of s3c, to see whether the firmware itself is brighter than the clip.
- Mega Line: inject the words of all three layers before comparing (s3c).
- LFO to Osc Ctrl on SUPER: the default and `--synth-fw-osc-ctrl` laws against the LLE, with the LFO rate word injected.
- LLE check of envelope, LFO and key terms on the full machine.
