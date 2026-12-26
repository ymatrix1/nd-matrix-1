# Farfisa and Pipe vibrato: the firmware's mechanisms without the scanner model

**Checked:** 2026-12-24
**Sources (local, never committed):** the OS v1.66 update file, `target/fw_unpacked/bank0_{CODE,SRAM}.bin`, the PNO core 1 image (`tools/ns4_dsp_images.py`, `tools/ns4_dsp_ldr.py --sram`), ARM listings read in a scratch directory.
**Question:** [organ-vibrato-types](organ-vibrato-types.md) leaves open the order of the four Farfisa vibrato types and their depth words. What does the ARM send, and can the engine run it?

## Answer

The Farfisa vibrato is not the Hammond scanner. It is an LFO inside the tone generator `0x122A71`, which bends the phase step of all twelve top octave oscillators. The ARM writes a rate and a depth word per type. Ported as opt-in `--farfisa-vibrato on`.

## 1. ARM words

Edit `0x16A` (values 0..3) is dispatched by a four entry table at `0xC0120AC4`. Bit 0 of the value picks the rate, bit 1 the depth.

| Type | Rate `DM 0xC27D6` | LFO | Depth `DM 0xC27D7` (vibrato on) | Peak |
|---|---|---|---|---|
| 0 | `0x000F1900` | 5.0 Hz | `0x01600900` | 1.07 %, 18.5 cent |
| 1 | `0x00118300` | 5.8 Hz | `0x01600900` | 1.07 %, 18.5 cent |
| 2 | `0x000F1900` | 5.0 Hz | `0x02C3DB00` | 2.16 %, 37 cent |
| 3 | `0x00118300` | 5.8 Hz | `0x02C3DB00` | 2.16 %, 37 cent |

With vibrato off the depth is 0 and the rate is still written. VERIFIED (run): `tools/arm_farfisa_vibrato.py arm`, 8 of 8 cases, both words to PNO core 1.

The names the panel shows for 0..3 were not read.

## 2. LFO law

| Item | Value | Status |
|---|---|---|
| step per DSP call (two frames) | phase += rate, 32 bit | VERIFIED (listing and oracle, [organ-farfisa-bass](organ-farfisa-bass.md) s2) |
| shape | `tri = 2 |x| - 1`, then `A tri + B tri^3 + C tri^5` (near sine) | same |
| step multiplier | `K = 2^30 (1 + shape depth / 2^31)`, `step = (K inc) >> 31` | same |
| start phase | 0 in both lanes (image) | VERIFIED (image) |
| coefficients | `DM 0xC27DA..DF`, equal in both lanes | VERIFIED (image) |

## 3. Port

`organ/farfisa_lfo.rs`. It drives the host rate divider (`ToneWheelSource::FarfisaWheels`) and the divider of `--farfisa-processor`, and replaces our scanner model on that layer. The program's type (organ block bits 135..136) sets `farfisa_vibrato_type`.

| Check | Result |
|---|---|
| multiplier word against the bit-exact model, four types, calls 1..4500 | within 2 units (`multipliers_follow_the_model`) |
| divider with the unit multiplier | the unmodulated step within 1 unit |
| the sound against the oracle or an instrument | not checked |

ASSUMED: the LFO is frozen while the processor stage is idle (the DSP runs it always); at the host rate the LFO advances a fraction of a call per sample.

## 4. Pipe (and Vox)

| Model | Firmware vibrato / chorus | Engine default |
|---|---|---|
| Pipe1, Pipe2 | detuned copy pair of the oscillator bank (enable byte to `0xC022D9F0`); no stage behind the mix stage ([pipe-video-gap](pipe-video-gap.md)) | the same copies, plus our scanner model on top (ASSUMED) |
| Vox | pitch LFO of the post stage `0x12272D`, depth by type ([organ-post-stage](organ-post-stage.md)) | the same (no scanner) |

`--pipe-vibrato on` drops the scanner on a Pipe layer that plays the bank with the firmware vibrato link. Test: `a_pipe_chorus_without_the_scanner_still_beats`.

## Implications

- With `--farfisa-vibrato on`, a Farfisa program's vibrato follows its stored type. The default does not change: the default Farfisa source is the legacy bus with our scanner model.

## Follow-ups

1. A recording of the four types on the instrument, for the names and the depth.
2. The Vox LFO words of the same handler family.
