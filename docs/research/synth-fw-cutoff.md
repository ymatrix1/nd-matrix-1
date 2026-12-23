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

`--synth-fw-cutoff` (`SynthLayer::fw_cutoff`, default off), strip chain only:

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

## 3c. Silk Pad against the LLE with the program words injected

Setup: core 2 stream from `tools/arm_dsp_capture.py`, plus the program's cutoff, envelope amount and ADR words (`synth_env_trace.program_words`), run through `synth_e2e_oracle.run_oracle` with and without the filter stage; native `synth_e2e_native`, note 60, velocity 100. Cutoff index from `synth_env_trace.py report`.

| Quantity | LLE | Native default | Native `--synth-fw-cutoff` |
|---|---|---|---|
| Cutoff index, envelope peak (semitones) | 97.00 | 86.28 | 97.02 |
| Cutoff index, end of 0.5 s hold | 88.69 | 78.47 | 86.68 |
| Centroid without the filter | 953 Hz | 452 Hz | 452 Hz |
| Centroid with the filter | 971 Hz | 287 Hz | 328 Hz |
| Filtered third-octave error against the LLE | | 25.9 dB | 17.5 dB |
| Harmonic 8, filtered minus unfiltered, 0.07 s / 0.35 s | +3 / +5 dB | -13 / -17 dB | -3 / -8 dB |

The native columns of the cutoff index rows come from `synth_env_native` (default and firmware envelope law).

- The port's cutoff follows the LLE. It moves native **toward** the LLE, while the 17-clip guard says it moves away from the hardware.
- The LLE is still far brighter than native: the SUPER oscillator is brighter, and the filter passes harmonic 8 where native cuts it. Which word makes the filter response differ is not isolated. Resonance, key tracking, velocity and Osc Ctrl words were not injected, so the LLE here is not the whole program.
- The hardware clip was not compared with the LLE here. So the clip result and the LLE result are not reconciled.

**Mega Line: no conclusion.** It has three layers and only layer A got the words; after the key the measured channel reads 52 + 12 semitones, not layer A's 77, so the measurement is of a voice without them.

 (17-clip D22 guard)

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

## Implications

- The firmware cutoff path is worse on the clips (s4), so it stays opt-in.
- The fitted factors are not explained. The static corner matches the LLE, so the hypothesis is that they compensate something outside it (stage, oscillator spectrum, `R` in the other stages, envelope); not tested. Fitting them again would not be evidence.

## Follow-ups

- Compare `pad_silk` and `mega_line` native against LLE audio with the firmware words, to find what the factors compensate.
- LLE check of envelope, LFO and key terms on the full machine.
