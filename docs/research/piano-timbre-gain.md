# Piano timbre (`Edt_Pno_kEq`, "Clav EQ"): a per-note gain and a sample DSP filter

- **Checked:** 2026-11-21; s7 (the filter) 2026-12-23
- **Sources (local, never committed):** OS v1.66 firmware (`target/fw_unpacked/bank0_CODE.bin`, `bank0_SRAM.bin`, ARM base `0xC0000000`), settled snapshot `target/keydown.snap`, the ARM harness (`tools/arm_*.py`), factory backup `.ns4b` (`Piano/Clavinet/Clavinet D6  6.1.npno` as the loaded sound). Committed: derived tables (`crates/nord-core/src/piano/timbre_gain_tables.rs`) and 108 oracle cases (`docs/research/data/piano-timbre-gain-cases.json`).
- **Question:** audio-remaining row 22 lists the Clav EQ and the LP+HP filter type as unmodelled. Which firmware routine consumes the piano `kEq` value, what does it do, and can it be ported with a check against an oracle render?

Tags follow `.agents/rules/provenance-in-code.md`. Decisions D209, D1259b, D1259c. Earlier negative result: [amp-types-789](amp-types-789.md) s4 (the edit sends only a reload trigger; the consumer was not found).

## 1. Result

| Item | Result | Tag |
|---|---|---|
| LP+HP (synth `kFltType` 3) | Already ported: stage `0x1257B2`, opt-in `--synth-stage3`, 1840 of 1840 oracle words (D177, [synth-filter-t3](synth-filter-t3.md)). Row 22 was stale. | VERIFIED |
| `kEq` consumer | A per-note gain (modes `0x10..=0x1A`) and, since s7, a filter request to the sample DSP (its use of the words is ASSUMED, s7.2). The handler `0xC011EC2C` maps the edit value to a **timbre mode** stored at `[[core + 0x390] + 0x5C]`, then triggers a sample reload. The voice-frame builder `0xC00AA520` reads the mode of a **new** voice at `[[core + 0x390] + 0x58]`. | VERIFIED (disassembly, ARM run) |
| Modes `0x10..=0x1A` | A per-note gain, velocity and key dependent, 0.1003 dB steps, delivered as the float word `amp / 2^23` to the SMP voice record (DM word `0x9252D`, first voice). It only attenuates. | VERIFIED 108 of 108 (99 timbre cases + 9 unity) |
| Law | s3. Tables `S`, `T1`, `T2` in ROM (11 modes x 128 words), level table `G`. | VERIFIED |
| Family map (edit value to mode) | s4. | VERIFIED for the generic path; EMPIRICAL for classes 2 and 3 (field not decoded) |
| Clav class modes `0, 1, 4, 5, 8, 9, 0xC, 0xF` | Below `0x10`: no gain tables in the builder, unity. The rockers act through the filter request of s2.1 (s7). | VERIFIED (words sent) |

## 2. Handler and builder

- `kEq` (`0x15C`) handler `0xC011EC2C` (helper `0xC00B281C`) picks a mode by the file class byte of the loaded `.npno` (`+0x44`), stores it at `+0x5C` and sends the reload trigger. The new mode becomes `+0x58` in a poll routine (s2.1); the harness writes `+0x58` directly.
- Frame builder `0xC00AA520` (args: `r2` key, `r3`/`r8` internal velocity) reads the mode. With `r2 = mode - 0x10` (modes `0x10..=0x1A` only) it indexes the tables and writes the gain word. Any other mode leaves the unity word `0.25` (`0x3E800000`).
- Sounding voices are retargeted by `0xC00C07D8` when the timbre changes, with a single-velocity approximation (`S[64]`). Not modelled.

### 2.1 Promotion of the mode, and the Clav at note-on (2026-12-22, OQ74)

- **Poll routine** (disassembly; ARM run shows the reads at `0xC00B36B0` / `0xC00B36B4` while idle): when `+0x5C != +0x58` or `+0x64 != +0x60`, it stores the mode in the request struct `[obj + 0x48] + 4`, calls `0xC00B29E8`, repeats this with `+0x64`, then copies `+0x5C` to `+0x58`. So the new mode takes effect when the request is sent, not when a reload completes. `0xC00B29E8` sends the filter row of the mode to the sample DSP (s7).
- **Clavinet D6, modes `0, 1, 4, 5, 8, 9, 0xC, 0xF` forced at `+0x58` and `+0x5C`:** the 70 ARM words of a note-on are equal to mode 0, except three voice-slot words (`0x92617`, `0x92526`, `0x92527`). Cases: note 60 velocity 90, note 24 velocity 127, note 84 velocity 30. So the rockers change no note-on word; they can act only through the request above or on the sound chips.
- **Limit:** in this harness the edit handler with the Clavinet loaded stores the generic-path modes (`kEq` 1 gives `0x10`), so the file class is not visible to it. The Clav row of s4 comes from the disassembly only.

## 3. Gain law

```text
sl  = r8 >> 3                                   r8 = internal velocity, curve 6 (piano-touch-curves.md)
idx = key + 128 r2
n   = ((S[sl + 128 r2] * T1[idx] + T2[idx]) * 10) >> 16     floor, n < 0 reads 0
amp = G[n] >> 2                 n <= 60
amp = G[n - 60 k] >> (k + 2)    n > 60, k subtractions of 60
word = f32(amp / 2^23)          unity amp = 0x200000 = 0.25
```

`G[i] = round(2^23 2^(-i/60))` at `0xC02A1A08` (`G[0] = 0x7FFFFF`). Tables: `S` `0xC02A1D94`, `T1` `0xC02A3394`, `T2` `0xC02A4994`. `r8` table `0xC02B3128 + 0x18 + 2 (v + 768)`. `sl = r8 >> 3` verified for 8 of 8 velocities. Mode 0x10 (Soft on the generic path) is flat -6.02 dB at low velocity and loses less at forte on high keys.

## 4. Family map

| File class (`.npno` `+0x44`) | `kEq` to mode | Note |
|---|---|---|
| 4 (Clav) | 0..7 give `0, 1, 4, 5, 8, 9, 0xC, 0xF` | below `0x10`, unity in the builder; filter only (s7) |
| 2, 3 | `kEq % 6` gives `0x13..0x17` (if `[sound + 0x64B8] <= 5` only three modes) | field undecoded; five-mode table used |
| 5, 6 | `kEq & 3`: `1` gives `0x19`, `2` gives `0x11`, `3` gives `0x12` | `0x19` carries an extra -3 dB word, not modelled |
| others, generic path | `kEq & 3`: `0, 0x10, 0x11, 0x12` | run for `kEq` 0..7 on the 9 entries of 6 banks: identical rows |

## 5. Reproduce

```powershell
uv run --with unicorn --with capstone python tools/arm_piano_timbre.py capture target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap --ns4b "<backup>.ns4b" --npno "Piano/Clavinet/Clavinet D6  6.1.npno" --out cases.json
python tools/piano_timbre_gain.py check target/fw_unpacked/bank0_CODE.bin
python tools/piano_timbre_gain.py rust target/fw_unpacked/bank0_CODE.bin > crates/nord-core/src/piano/timbre_gain_tables.rs
```

`check`: 108 cases, 0 differences. Rust test `piano::timbre_gain::tests::matches_the_arm_oracle_cases` runs the same cases (11 modes `0x10..=0x1A` and mode 0, keys 24, 60, 96, velocities 30, 80, 127).

## 6. Port

Opt-in `--firmware-piano-timbre` (`PianoLayer::firmware_timbre_gain`): the layer gain of a new note is multiplied by the timbre factor, and `process_timbre` skips the engine EQ contour while a gain mode is active. Default off; no default flip. A hardware clip of Soft / Mid / Bright against the engine contour is needed to approve a flip.

## 7. The filter on the sample DSP (2026-12-23, OQ74)

### 7.1 What the ARM sends

`0xC00B29E8` (request struct `[obj + 0x48]`: word 1 = mode, word 2 = `[obj + 0x64]`) sends 185 messages to the sample DSP (comm 4) per layer.

| Item | Value | Tag |
|---|---|---|
| Layer blocks | DM `0xB2073 + 0xA8 * layer`, four layers; inside a block the right copy is `+0x54` | VERIFIED (ARM run) |
| Block layout | 12 sections of 7 words: 5 coefficients, 2 states (written 0 with every row) | VERIFIED |
| Sections 1..11 | the 55 word ROM row `0xC02AE850 + 220 * mode` (OS v1.66; `0xC02AEBB8` on v1.68), both copies | VERIFIED: 0 of 110 words differ for 19 modes (the eight Clav ones and `0x10..=0x1A`) x 4 layers, with the mode written into the request (`filter` below) |
| Section 0 | a second ROM table, row `[obj + 0x64]`; row 0 is unity, rows 1 and 2 are one pole low-passes. Its meaning is not decoded; the port leaves it unity | unity VERIFIED at 0 (every run of `filter`); rest OPEN |
| DM `0xB2031` | 1, written last (update flag read by the DSP) | VERIFIED |

On v1.68 the 27 ROM rows at `0xC02AEBB8` are byte identical to the v1.66 ones, and `arm-addr-v166-v168.csv` translates the request routine and the ROM address of the check. The `filter` run itself is VERIFIED on v1.66 only: on v1.68 it stops earlier, in `arm_piano_load.select_sound` (invalid instruction).

```bash
uv run --with unicorn --with capstone python tools/arm_piano_timbre.py filter target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap --ns4b "<backup>.ns4b" --npno "Piano/Clavinet/Clavinet D6  6.1.npno"
```

### 7.2 How the DSP runs it

| Item | Evidence | Tag |
|---|---|---|
| Descriptors | The data image holds a ring of 13 word accelerator descriptors with coefficient index `0xB2073`, `0xB20C7`, ... (one per layer and channel), input `0xB2033`.., output `0xB2053`.., `CTL2 = 0xB` (twelve biquads, window one sample) | VERIFIED (data), meaning of the fields ASSUMED (the FIR descriptor order of the same chip) |
| Signal | The voice loop writes each layer mix through `DM(0x9409C) = 0xB2033` | VERIFIED (disassembly) |
| Word order | `b0, b1, a1, b2, a2`, `y = b0 x + b1 x1 + b2 x2 + a1 y1 + a2 y2`. Of the 24 placements times two signs, only those with the feedback words at positions 2 and 4 with sign `+` are stable for all 96 non-unity sections of modes `0..=0x1A`; `b1` before `b2` follows from mode 4 (`(1 - z^-1)^2` over `1 - 1.98 z^-1 + 0.98 z^-2`) | ASSUMED: inferred by elimination from stability, not compared with accelerator or hardware output |
| Rate | 43,402.34 Hz ([dsp-frame-rate](dsp-frame-rate.md)) | ASSUMED for the sample DSP |
| Audio | The LLE does not model the IIR accelerator, so it cannot play this filter. It does play piano programs (`smp-key` with the `SMP_BUS_TAP` stand-in, [lle-smp-census](lle-smp-census.md)). **No audio oracle for the filter.** | open |

Response per mode ([piano-timbre-filter-response.csv](data/piano-timbre-filter-response.csv), dB at 50 Hz to 12.8 kHz):

| Modes | Used by | Shape | Peak gain 20 Hz to 20 kHz |
|---|---|---|---|
| `0, 1, 4, 5, 8, 9, 0xC, 0xF` | Clav, `kEq` `0..=7` | `0` flat; `1` a band around 200 to 400 Hz; `4` peaks near 1.6 kHz; `8` cuts the bass hardest (-27 dB at 50 Hz) | up to +10 dB |
| `0x10` | generic Soft | low-pass: +6 dB to 800 Hz, -32 dB at 12.8 kHz | +6 dB |
| `0x11` | generic and classes 5/6 Mid | bell near 800 Hz | +7.5 dB |
| `0x12` | generic and classes 5/6 Bright | treble boost, +11 dB at 6.4 kHz | +11 dB |
| `0x13..=0x15` | Electric Soft, Mid, Bright | low-pass, bell near 1.6 kHz, wide treble boost | +2, +10, +14 dB |
| `0x16..=0x18` | `0x16`, `0x17`: Electric Dyno1, Dyno2; `0x18` not reached by the map | treble boosts around +20 dB from 3.2 kHz up | +19 to +21 dB |
| `0x19` | classes 5/6 Soft | unity | 0 dB |
| `0x1A` | not reached by the map | bass-side boost, -28 dB at 12.8 kHz | +11 dB |

The mode of an Electric timbre follows `mode_for_class` (five-mode family, EMPIRICAL, s3).

### 7.3 The generic and Electric modes are filtered too

Section 1 read these modes as a gain only. That was incomplete: the request routine sends the row of every mode, and the rows of `0x10..=0x18` and `0x1A` are not unity. The firmware therefore sets the per-note gain and sends the filter words; that the DSP runs them as a filter is ASSUMED (s7.2).

### 7.4 Port

Opt-in `--firmware-piano-timbre` plus an OS update file in `NS4_WAVE_TABLES` (`piano/timbre_filter/`): the eleven sections of the layer's mode replace the engine contour on the layer's stereo sum, moved from 43,402.34 Hz to the host rate by a bilinear all-pass substitution (DC and Nyquist gains kept). On a class 4 sound the stored `kEq` value (`PianoLayer::timbre_rocker`) indexes the Clav modes of s4 (`CLAV_MODES`: value 6 selects mode `0xC`, so the values 6 and 7 are played) and `mode_for_class` otherwise, the same map as the per-note gain. Without the file, gain modes play the gain only and the Clav keeps the contour. By default nothing changes.

Checked: with the real Clavinet D6 sample the ratio of the filtered to the unfiltered layer output equals the retuned table response (harmonics 1 to 40 of a C3 note within 0.06 dB for all eight Clav values; layer RMS against the flat output -10.0 to +8.0 dB, peak 0.38; a scratch test, not committed).

Open: section 0 (the rocker order is s9); the Electric mode family; the gain of the whole path against a hardware clip (no keyboard).

## 8. Audio comparison with the LLE (2026-12-23)

The LLE now has an opt-in model of the IIR accelerator, and the native filters were compared with it: [smp-iir-accelerator](smp-iir-accelerator.md). It supersedes the "no audio oracle" statements of s7.

## 9. Which rockers each `kEq` value is (2026-12-23, OQ74)

`tools/arm_clav_rockers.py` presses the panel TIMBRE key (`0x20,0,6`) in the booted v1.66 firmware and reads the LED frame buffers that the SRAM refresh routine shows (`0x8000C0C0..`, active low) the name the pop-up's list getter returns and the OLED strings, each labelled by the `kEq` value the step routine computes. No piano is loaded, so a hook forces the piano type of `0xC0180E18` (0 acoustic, 1 class 4, 2 Electric). Committed run: [clav-rocker-leds.json](data/clav-rocker-leds.json).

| Item | Result | Tag |
|---|---|---|
| Step | A step adds 1 to `kEq`, modulo 8 on type 1, 4 on type 0, 6 on type 2, and returns to 0 (`keq_sequence` in the committed run; `check_steps` fails otherwise) | VERIFIED (ARM run, `0xC017C5F8` / `0xC017C618`) |
| LEDs | Three TIMBRE LEDs. Acoustic values 1, 2, 3 (`Soft`, `Mid`, `Bright`) light one each. On a Clav, value bit 0 lights the `Soft` LED, bit 1 the `Mid` LED, bit 2 the `Bright` LED, for all 8 values | VERIFIED (ARM run) |
| Names | Second LED = `Treble`, third = `Brilliant`: manual p.26 lists Soft, Treble, Brilliant; the Clav name list is `Brilliant`, `Soft+Brill`, `Treb+Brill`, `Soft+Trb+Brill` | EMPIRICAL (no panel photo or hardware) |
| Response | Mode `0x1` (bit 0) cuts the treble, `0x4` (bit 1) peaks at 1.6 kHz, `0x8` (bit 2) cuts the bass most and peaks at 3.2 kHz | VERIFIED rows, ASSUMED word order (s7.2) |

| `kEq` | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|---|
| Rockers down | none | Soft | Treble | Soft, Treble | Brilliant | Soft, Brilliant | Treble, Brilliant | all |
| Filter mode | `0x0` | `0x1` | `0x4` | `0x5` | `0x8` | `0x9` | `0xC` | `0xF` |

The mode bits are 0, 2 and 3 of the value's bits 0, 1 and 2 (7 gives `0xF`, not `0xD`).

**The pop-up text disagrees.** The list getter (`0xC017A1A0`) takes the name at index `min(kEq, 3)` of the four Clav names (count 4). Observed for all 8 values (`popup_name`): 0..3 return `Brilliant`, `Soft+Brill`, `Treb+Brill`, `Soft+Trb+Brill`, and 4..7 return the last (VERIFIED, ARM run). The OLED strings (`drawn`) were seen for 0..3 only; on 4..7 no text was set, so what stays on screen there is ASSUMED to be the unchanged last name. The four names are those of values 4..7 above, so the text looks offset by 4 (ASSUMED: a firmware slip; not seen on hardware). Reading the pop-up as the value instead contradicts the LEDs (value 0 lights none).

```bash
uv run --with unicorn python tools/arm_screens.py boot target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --out target/oled/state.bin
uv run --with unicorn python tools/arm_clav_rockers.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --state target/oled/state.bin --out docs/research/data/clav-rocker-leds.json
```

## Implications

- The hardware piano timbre is, under the s7.2 assumptions (not checked against audio), a filter on the layer mix (s7) plus, for the generic and Electric modes, a velocity-dependent level tilt on the sample voice. The engine EQ contour (`piano.rs`) is a different model; both stay selectable.
- Row 22: To Rotary is closed (D195), the morph slots are D159 / D166 / D204, the Clav rocker filter and the filters of the generic and Electric modes are ported opt-in (s7).
- With an OS update file, the opt-in plays both the gain and the filter of the generic and Electric modes (without it, the gain only). The filters are compared with the LLE accelerator model (s8), not with a hardware recording.

## Follow-ups

1. Decode the second setting `[obj + 0x64]` (s7.1).
2. Decode `[sound + 0x64B8]` (five versus three EP modes).
3. Model the voice retarget (`0xC00C07D8`), the `0x19` -3 dB word, the flag branch and the octave shift.
4. Hardware clip of Soft / Mid / Bright to decide a default.
