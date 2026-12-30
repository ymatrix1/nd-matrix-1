# The de-emphasis of the piano sounds

- **Checked date:** 2026-12-24.
- **Sources (local, never committed):** OS v1.66 ARM image under the unicorn harness, the 38 `.npno` files of the factory bank. Nothing was checked on hardware and no audio was compared.
- **Question:** [piano-timbre-gain](piano-timbre-gain.md) s7.1 left section 0 of the layer filter open: a ROM row chosen by `[obj + 0x64]`. Who chooses it?

## Result

| Item | Result | Tag |
|---|---|---|
| Source of the row | header byte `0xB5` of the `.npno`: equal to `[obj + 0x64]` on 38 of 38 files, and the core follows a patched byte (0 and 2 on Velvet Grand) | VERIFIED (run) |
| When it is sent | at the sound select, with the timbre off (mode 0): the five words of section 0, `b0, 0, a1, 0, -0` | VERIFIED (run) |
| Edits and pedals | no piano edit id `0x150..0x19D`, `0xD8`, `0xE7`, `0xB4`, `0x1A7` (values 1, 2) nor CC64 / 66 / 67 changes it (Velvet Grand, Clavinet) | EMPIRICAL (one-off run) |
| Row 0 | unity: Clavinet D6, the three harpsichords, Ballad EP1, DigiGrand 1, Hybrid EP | VERIFIED (run) |
| Row 1 | `b0 = 0x3EBACD9F` (0.3649), `a1 = 0x3F229931` (0.6351): grands, uprights, EGrand, DigiGrand 2, DX, Vibraphone, Wurlitzer 2 | VERIFIED (run) |
| Row 2 | `b0 = 0x3E86CB53` (0.2633), `a1 = 0x3F3C9A56` (0.7367): EP1 to EP9, Wurlitzer 1, Marimba | VERIFIED (run) |
| Shape | one pole low-pass, unity at DC, -3 dB at 3,190.6 Hz (row 1) and 2,127.2 Hz (row 2) at 43,402.34 Hz; Nyquist -13.03 dB (row 1) and -16.39 dB (row 2) | HRM rev. 1.1 p. 7-63, 7-66 + TCB ring + modelled `IirAccel` (no hardware chip capture); board crystal and external clock ASSUMED (see below) |

Read as a de-emphasis of sample data stored with its highs raised, as the SY does per stroke for `.nsmp4` samples ([sample-deemphasis](sample-deemphasis.md)). That reading of the intent is ASSUMED; the words and when they are sent are not.

## Port

Opt-in (`PianoLayer::firmware_deemphasis`, `--firmware-piano-deemphasis`, `piano/deemphasis.rs`; [D1547](../decisions/D1547-piano-sound-deemphasis.md), [D2035](../decisions/D2035-piano-deemphasis-default.md)): the sum of a layer's sample voices runs through the row of its sound, moved to the host rate by the all-pass substitution of the timbre filter. The modelled pedal noise is added after it. It needs no OS file.

The default stays off because [D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md) conditions 1 (residual `ASSUMED` parts), 4, and 5 are not met: the word order rests on the ADSP-214xx HRM layout plus the firmware's TCB ring and our `IirAccel` model of that manual (not independent hardware proof), the 43,402.34375 Hz rate is the firmware design literal with cross-checks while the board crystal and external clock remain `ASSUMED`, no 384-program sweep before/after was run, and `Classic Wurly` (`kEq = 3`, row 2) regresses against the LLE on the default path without `--firmware-piano-timbre`.

## LLE verification (2026-12-29)

With the SMP IIR accelerator on by default in `lle_engine_run` (`ns4-iir1`, `ns4-pps8`), `tools/piano_deemphasis_lle.py` checks both that the firmware itself writes section 0 and how native renders compare against the LLE with no injected messages, poked coefficients, or harness shortcuts.

### Firmware reaches the filter (`probe`)

`--probe smp:0xB2073:5 --probe smp:0xB20C7:5 --wwatch smp:0xB2073:5` on `lle_engine_run --fx-routing firmware`:

| Program | `.npno` | Byte `0xB5` | `pc 0x1c05ea` stores | Section 0 L (`0xB2073`) and R (`0xB20C7`) |
|---|---|---:|---:|---|
| Astoria Grand | Astoria Grand Lrg 6.1 | 1 | 20 | `3ebacd9f 00000000 3f229931 00000000 80000000` (match) |
| Velvet Grand | Velvet Grand Med 6.1 | 1 | 20 | `3ebacd9f 00000000 3f229931 00000000 80000000` (match) |
| Felt Upright | Felt Upright Lrg 6.2 | 1 | 20 | `3ebacd9f 00000000 3f229931 00000000 80000000` (match) |
| Classic Wurly | Wurlitzer 1  6.3 | 2 | 30 | `3e86cb53 00000000 3f3c9a56 00000000 80000000` (match) |
| French Harpsi | French Harpsi 1D  6.1 | 0 | 10 | `3f800000 00000000 00000000 00000000 00000000` (match) |
| Classic Wah Clav | Clavinet D6  6.1 | 0 | 20 | `3f800000 00000000 00000000 00000000 00000000` (match) |

All 6/6 factory programs match header byte `0xB5` on both channels, written by the SMP firmware itself (`pc 0x1c05ea`). Tag: VERIFIED (full-machine run, no shortcuts).

### Native vs LLE audio comparison (`compare`, note 60, dry vs `--fx-reverb off`)

Data: [piano-deemphasis-lle.csv](data/piano-deemphasis-lle.csv). Colour gap is `max - min` across four level-aligned held bands (low 60..500, mid 500..2000, high 2000..6000, air 6000..12000 Hz).

| Program | Row | Vel | Off colour (dB) | On colour (dB) | Delta (dB) | Off air (dB) | On air (dB) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Astoria Grand | 1 | 40 | 9.86 | 4.49 | -5.37 | +10.41 | +3.16 |
| Astoria Grand | 1 | 80 | 12.94 | 11.88 | -1.07 | +11.15 | +4.33 |
| Astoria Grand | 1 | 110 | 14.89 | 8.82 | -6.06 | +15.34 | +9.26 |
| Velvet Grand | 1 | 40 | 22.90 | 21.78 | -1.12 | +9.44 | +2.18 |
| Velvet Grand | 1 | 80 | 18.69 | 17.59 | -1.11 | +11.21 | +4.72 |
| Velvet Grand | 1 | 110 | 10.94 | 6.52 | -4.43 | +11.75 | +5.46 |
| Felt Upright | 1 | 40 | 8.19 | 2.93 | -5.26 | +9.23 | +2.12 |
| Felt Upright | 1 | 80 | 7.24 | 6.46 | -0.78 | +8.04 | +0.73 |
| Felt Upright | 1 | 110 | 7.08 | 3.29 | -3.78 | +8.19 | +1.08 |
| French Harpsi | 0 | 40/80/110 | 2.43 | 2.43 | +0.00 | +0.29 | +0.29 |
| Classic Wurly (no fw timbre) | 2 | 40 | 3.98 | 10.36 | +6.38 | +3.24 | -7.99 |
| Classic Wurly (no fw timbre) | 2 | 80 | 5.68 | 9.03 | +3.34 | +4.92 | -6.36 |
| Classic Wurly (no fw timbre) | 2 | 110 | 6.78 | 10.91 | +4.13 | +3.82 | -4.98 |
| Classic Wurly (`--firmware-piano-timbre`) | 2 | 40 | 10.07 | 8.19 | -1.88 | +9.74 | -0.65 |
| Classic Wurly (`--firmware-piano-timbre`) | 2 | 80 | 10.85 | 8.72 | -2.13 | +11.14 | +0.79 |
| Classic Wurly (`--firmware-piano-timbre`) | 2 | 110 | 9.41 | 2.37 | -7.04 | +10.64 | +2.45 |

`Classic Wurly` has `kEq = 3` (section 1 Electric Bright boost in the firmware). Without `--firmware-piano-timbre`, native substitutes an assumed Bright contour that under-boosts the highs, so adding row 2 de-emphasis alone over-darkens air (`+3.24..+4.92` dB down to `-4.98..-7.99` dB) and worsens both colour gap and band RMSE at all three velocities.

Re-measured with `--firmware-piano-timbre` on both sides (`Classic_Wurly_fw_timbre` rows in [piano-deemphasis-lle.csv](data/piano-deemphasis-lle.csv), `NS4_WAVE_TABLES` set to OS v1.66 `.exe`), all three velocities improve: colour gap `-1.88`, `-2.13`, `-7.04` dB; band RMSE `7.07 -> 3.96`, `7.99 -> 4.56`, `5.85 -> 2.50` dB; air `+9.74 -> -0.65`, `+11.14 -> +0.79`, `+10.64 -> +2.45` dB.

## Word order and sample rate (2026-12-29)

### Word order: HRM layout + firmware TCB ring (modelled `IirAccel`, not independent hardware proof)

The ADSP-214xx SHARC Processor Hardware Reference (rev. 1.1, Figure 7-10 on p. 7-63 and "Coefficient Memory Storage" on p. 7-66) defines the IIR accelerator section layout in internal memory as `Ak0, Ak1, Bk1, Ak2, Bk2, Dk2, Dk1`, with `Akx = bx` and `Bkx = -ax` (MATLAB convention) and all adders summing (`+`). In the port's difference equation `y = b0 x + b1 x1 + b2 x2 + a1 y1 + a2 y2`, the five stored words are `[b0, b1, a1, b2, a2]`.

Executed checks (no physical hardware chip in this repository; the executed test runs our `nord_sharc::core::periph::iir_accel::IirAccel` model of the ADI HRM PDF, so it confirms consistency with the manual and firmware TCB ring rather than independently proving hardware order):

- `tools/piano_deemphasis_lle.py probe` (6/6 factory programs, 0 failed): the SMP firmware (`pc 0x1c05ea`) writes the exact row words into both left (`0xB2073`) and right (`0xB20C7`) section 0 buffers.
- `nord_sharc::runner::listing_checks::smp_tcb_ring_executes_deemphasis_and_identifies_hrm_order`: verifies all 8 descriptors of the real SMP TCB ring (`0xB2313..0xB237A`, `CCIIR = 0x2A`, `CMIIR = 1`, `CIIIR = 0xB2073 + 0x54 ch`, `IIRCTL2 = 0xB` for 12 biquads and window 1 sample) and executes our `IirAccel` model on the ring with row 1 (`0x3EBACD9F, 0, 0x3F229931, 0, 0x80000000`) and row 2 (`0x3E86CB53, 0, 0x3F3C9A56, 0, 0x80000000`). The impulse response matches `y[n] = b0 * a1^n` to `1e-6`, and negative feedback fails immediately at `n = 1`.
- `nord_core::piano::deemphasis::tests::hrm_order_and_sign_uniquely_give_unity_dc_one_pole_low_pass`: checks all ordered pairs of slots and both feedback signs for the two non-zero words of rows 1 and 2; only `(0, 2, +1)` and its symmetric swap `(2, 0, +1)` give a strictly decaying unity-DC one-pole low-pass (`b0 + a1 = 1.000000` for both rows; flipping the sign gives DC gain -13.03 dB for row 1 and -16.39 dB for row 2), and HRM p. 7-66 fixes word 0 as `b0` (`h[0] = b0 < a1`).

The existing word order in `crates/nord-core/src/piano/deemphasis.rs` matches the HRM and firmware TCB ring. No code change to `ROWS` or `process()` is required.

### Sample rate: 43,402.34375 Hz firmware design literal with cross-checks; board crystal and external clock ASSUMED

What the SMP firmware actually programs:

- **PLL (`PMCTL`):** `PLLM = 18`, `PLLD = 2`, `INDIV = 0`, `SDCKR = 2.5` (`fCCLK = 18 * CLKIN`; does not set the audio rate).
- **SPORT0 (`SPCTL0 = 0x020C21F0`):** `ICLK = 0`, `IFS = 0`, `SLEN = 31` (32-bit), `FSR = 1` (external clock and frame sync; no internal divider).
- **DAI/SRU:** `SPORT0_CLK_I <- DAI_PB05_O`, `SPORT0_FS_I <- DAI_PB09_O`, both pins configured as inputs (`PBEN = LOW`); no PCG register (`0x24C0..0x24CB`) written ([sharc-sru-routes](sharc-sru-routes.md)).
- **IIR TCB (`0xB2313..0xB237A`):** `IIRCTL2 = 0xB` (12 biquads, window = 1 sample per DMA run, one window per SPORT frame interrupt).

Because SMP is a clock slave, the audio rate comes from the ARM's single global literal and cross-checks:

- **ARM design rate (`tools/dsp_frame_rate.py`):** `0x47298A58` = `43,402.34375 Hz = 44,444,000 / 1024` (v1.66 and v1.68), matching FX delay words (6/6 exact), SY saw fade (5 kHz / 15 kHz), Pipe bank (92/92 wheels within 0.35 cent), B3 generator (note 60 +0.18 cent), and Vox word (C1 +0.0001 cent).
- **SMP LLE tap cross-check ([smp-interrupt-rate](smp-interrupt-rate.md) s2):** Astoria Grand tap pitch `0.00603008` cycles/frame x `43,402.34375` = 261.72 Hz (+0.62 cent vs C4); 44.1 kHz gives +28.2 cent and 48 kHz gives +174.9 cent.
- **Hardware recordings ([audio-clock](audio-clock.md) s9, s10):** arpeggiator step +202 ppm +/- 200 ppm vs `F`, demo chords within 2 cent.

External inputs not present in firmware (remain **ASSUMED**): the board crystal frequency (`CLKIN` approx 22.222 MHz inferred from the 400 MHz ADSP-21489 limit and `44.444 MHz / 2`), the external device driving DAI pins 5 and 9, converter `MCLK / fs`, and the 0.50 cent residual in the SMP step base (`0.80618` vs `35,000 / F = 0.806413`, i.e., 43,414.6 Hz vs 43,402.34 Hz; 0.028%). Even at 43,414.6 Hz, row 1's -3 dB corner moves by only +0.91 Hz (3,190.63 to 3,191.54 Hz) and row 2's by +0.60 Hz (2,127.15 to 2,127.75 Hz). The existing `FIRMWARE_FRAME_RATE_HZ` rate in `retuned()` is correct.

### Classic Wurly regression impact

Because neither the word order nor the sample rate in `piano/deemphasis.rs` changed, the Classic Wurly numbers in [piano-deemphasis-lle.csv](data/piano-deemphasis-lle.csv) with `--firmware-piano-timbre` off are unchanged (colour gap `3.98 -> 10.36`, `5.68 -> 9.03`, `6.78 -> 10.91 dB`; air delta `+3.24 -> -7.99`, `+4.92 -> -6.36`, `+3.82 -> -4.98 dB` at vel 40/80/110). Classic Wurly has `kEq = 3` (Electric Bright boost in firmware section 1); with timbre off, native applies its assumed Bright contour while row 2 de-emphasis cuts air up to -16.39 dB at Nyquist. With `--firmware-piano-timbre` on, all 3 velocities improve (-1.88 to -7.04 dB colour gap).

## Reproduce

```bash
uv run --with unicorn python tools/arm_piano_deemphasis.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
    --ns4b "<backup>.ns4b"
uv run python tools/piano_deemphasis_lle.py probe \
    --backup "<backup>.ns4b" --lle-dir DIR --bin-dir target/release --work W
uv run python tools/piano_deemphasis_lle.py compare \
    --backup "<backup>.ns4b" --lle-dir DIR --bin-dir target/release --work W \
    --out docs/research/data/piano-deemphasis-lle.csv
NS4_WAVE_TABLES="<os-update>.exe" uv run python tools/piano_deemphasis_lle.py compare \
    --backup "<backup>.ns4b" --lle-dir DIR --bin-dir target/release --work W \
    --off-flag="--firmware-piano-timbre" \
    --on-flag="--firmware-piano-timbre --firmware-piano-deemphasis" \
    --out docs/research/data/piano-deemphasis-lle-timbre.csv
```

## Implications

- 31 of the 38 factory sounds have row 1 or 2; 315 piano layers in 280 factory programs play one (test `factory_program_census_of_the_rows`).
- Of those, **98 active piano layers (row 1: 57, row 2: 41) in 87 factory programs (row 1: 52, row 2: 40)** pair row 1 or 2 with a non-zero `kEq` (pinned by `factory_program_census_of_the_rows`).
- Default renders remain unchanged from `origin/main` ([D1547](../decisions/D1547-piano-sound-deemphasis.md), [D2035](../decisions/D2035-piano-deemphasis-default.md)). Use `--firmware-piano-deemphasis` to enable de-emphasis.

## Follow-ups

- Decide whether the HRM + TCB ring word order and the design-rate cross-checks (board crystal and external clock still `ASSUMED`) satisfy the owner under D2026 condition 1.
- Run the 384-program sweep before and after, and decide how to handle the 87 factory programs (98 layers) pairing row 1 or 2 with a non-zero `kEq` before flipping the default.
- Compare an off and an on render of one grand note with a hardware recording.
