# The DSP port topology from the firmware's own set-up (SPORT, DMA, DAI, SEC)

- **Checked:** 2026-12-26, OS v1.66 (container fnv1a64 `5fd75f195e3671be`), bean `ns4-lla4` (audit rows A04, A09).
- **Sources (local, never committed):** the five DSP images of the OS update (`tools/ns4_dsp_images.py`), flat SRAM and L2 images (`tools/ns4_dsp_ldr.py`, `tools/ns4_dsp_raw.py`). Code: `crates/nord-tools/src/bin/dsp_port_table.rs`. Background: [lle-fx-routing](lle-fx-routing.md), [sharc-sru-model](sharc-sru-model.md), [sy-pitch-sport3](sy-pitch-sport3.md), [sharc-audio-bus](sharc-audio-bus.md).
- **Question:** which SPORT, DMA ring, buffer, DAI register and SEC source does each DSP core set up, and what of the chip to chip wiring follows?

Tags: **VERIFIED** = printed by the command below from the images, **EMPIRICAL** = a reading that the data supports but no document states, **ASSUMED** = chosen.

## 1. Method

Each core boots under its preset with the register census on. The registers it writes are printed, and every SPORT DMA ring is followed from the channel's `DSCPTR_NXT` (2157x) or chain pointer (2148x) until it closes.

```bash
python tools/ns4_dsp_images.py target/fw_unpacked/bank0_CODE.bin --out IMG
for c in FX:0 PNO:1 ORG:2; do python tools/ns4_dsp_ldr.py IMG/dsp_image_${c#*:}_${c%:*}.bin --sram DIR/${c%:*}; done
mkdir -p DIR/SY DIR/SMP
python tools/ns4_dsp_raw.py IMG/dsp_image_3_SY1SY2.bin --sram DIR/SY/core1_sram.bin
python tools/ns4_dsp_raw.py IMG/dsp_image_4_SMP.bin --sram DIR/SMP/core1_sram.bin
cargo run --release -p nord-tools --bin dsp_port_table -- DIR
```

## 2. Summary

| Item | Finding | Tag |
|---|---|---|
| Who programs the ports | Core 1 of FX, PNO and ORG, SY1SY2 and SMP. Core 2 of FX, PNO and ORG sets up no SPORT DMA channel; the rings of core 1 address both cores' memory | VERIFIED |
| Ring depth | Every ring is two halves (ping, pong) | VERIFIED |
| Direction | The DMA `WNR` bit and `SPCTL` bit 25 (`SPTRAN`) agree on every row | VERIFIED |
| Gains | No DMA ring or SPORT register scales a sample: any gain is in DSP code | VERIFIED (no field for it in the descriptor) |
| SEC sources | Each chip's core 1 writes exactly one `SEC_SCTL`: FX and PNO source 94 (SPORT3 A DMA), ORG source 90 (SPORT2 A DMA). Those are the only channels whose descriptors set the DMA interrupt | VERIFIED |
| Pass start | So a half of that transmit ring ending raises the core 1 interrupt: FX strip and SMP side `SPORT3A`, PNO strip `SPORT3A`, ORG core 1 strip `SPORT2A` | VERIFIED registers, EMPIRICAL reading (the handler was not traced here) |
| Multichannel | `SPMCTL` `0x1311` and `CS0` `0xfffff` on the 2157x, `NCH = 19` on the 2148x: 20 slot frames | VERIFIED values, ASSUMED field names on the 2157x |

`--sec-id 94` of the PNO harness was chosen from a DMA status clear and tagged ASSUMED. It is the one source the PNO image enables.

## 3. Which buffers pair across chips

The descriptors name memory, not the far end of a wire. The pairs below match by word count per half; only the first three rows have independent support.

| Transmitter (words per half) | Receiver (words per half) | Tag |
|---|---|---|
| Strips: PNO `SPORT3A` core 2 `DM(0xB0000)` 80, ORG `SPORT2A` core 1 80, ORG `SPORT2B` core 2 80 | FX `SPORT1A` `DM(0xC01BC)`, `1B` `DM(0xC01E4)`, `2A` `DM(0xC020C)`, 80 each | EMPIRICAL (D482: which transmitter lands in which block, [lle-fx-routing](lle-fx-routing.md) s1) |
| SY1SY2 `SPORT0A..2B`, 6 x 40 | PNO `SPORT0B` core 2 `DM(0xB0078)` 80, ORG `SPORT1A` core 1 80, ORG `SPORT1B` core 2 80 | EMPIRICAL ([lle-fx-routing](lle-fx-routing.md) s5); the order of the pairs ASSUMED |
| SMP `SPORT0A` 20 | FX `SPORT3B`, 40 words over both cores (two SMP blocks) | EMPIRICAL (s6 of the same note) |
| PNO `SPORT0A` 40 and ORG `SPORT0A` 16 + 24 | FX `SPORT0B`, 19 + 21 + 19 + 21 | ASSUMED (count only) |
| FX `SPORT2B` 20 + 20 | ORG `SPORT3B` `DM(0xB00C8)` 20 + 20, PNO `SPORT2A` core 1 `DM(0xB0078)` 40 | ASSUMED (count only) |
| Sample pitch words of the voice cores | SY1SY2 `SPORT3A`, `3B` (40 words per half) | [sy-pitch-sport3](sy-pitch-sport3.md) |

The DAC ring is FX core 1 `SPORT0A`, `DM(0xC0430)` / `DM(0xC0440)`, 16 words (VERIFIED descriptors; that it feeds the converter is D482's reading). FX `SPORT3A` also transmits (8 words of core 1 and 12 of core 2 per half); its far end is not identified.

FX core 1 to core 2 needs no SPORT: the FX receive rings write core 2's memory directly.

## 4. The "DMA-filled pass-input words"

`runner/system.rs` re-stores `DM(0xB0078)` (20 words) and `DM(0xB00C8)` (12 words) of ORG core 2 before each pass. From the rings of ORG core 1:

| Range in the stub | Ring that fills it | Size in the ring |
|---|---|---|
| `DM(0xB0078)`, 20 words | `SPORT1B` receive, core 2, pong `DM(0xC0078)` (the SY frame) | 80 words per half |
| `DM(0xB00C8)`, 12 words | `SPORT3B` receive, core 2, pong `DM(0xC00C8)` | 20 words per half |

Both ranges of the stub are therefore shorter than the DMA blocks and cover only the ping half (VERIFIED). The stub changes no value, so no error bound follows from this note; feeding those words is still open.

## 5. Not settled

| Item | State |
|---|---|
| DAI pin routing of FX, PNO, ORG | Raw register values only (section 6). The SRU field codes of the ADSP-2157x are not in the repository; the 21489 table must not be applied to them. 2026-12-27: the public source is the ADSP-SC57x/2157x Hardware Reference (part 82-100130-01, `adsp-sc57x-2157x_hwr.pdf` on analog.com); the site refused automated fetches (HTTP 503), so it needs a local copy. VERIFIED from section 6 without it: the 12 PORT registers at `0x31004000` are equal on the three core 1 images, so the three chips set up their DAI pins' GPIO side alike; the SRU words at `0x310C9xxx` differ, and only FX core 1 sets `0x310C90C0` (`0x1EF7BDFC`), where PNO and ORG write 0 (the meaning of these words is not decoded) |
| Board wiring (which pin reaches which chip) | No schematic; OQ105 |
| Hop latency | Answered 2026-12-27: two periods per chip to chip hop, on the assumption that all rings switch halves together ([dsp-pass-phase](dsp-pass-phase.md) s2). `AudioBus` keeps one tick |
| Phase of FX against tone passes | Each chip is started by its own transmit ring; with one frame clock the starts coincide ([dsp-pass-phase](dsp-pass-phase.md) s2). The clock is outside the chips (OQ105) |
| `default_routes` | Unchanged. Its `fx1 -> fx2` and all-into-`fx1` shape does not follow from the rings; `--fx-routing firmware` (D482) is the route that does, for the strips, SY and SMP |

## 6. Table

Output of the command of section 1 (v1.66).


### FX core1

| Half | SPCTL | MCTL | CS0 | Direction | Units | Buffers (words) |
|---|---|---|---|---|---|---|
| SPORT0A | 0x30219f1 | 0x0 | - | transmit | 2 | core 1 DM(0xc0430) 16; core 1 DM(0xc0440) 16 |
| SPORT0B | 0x10821f1 | 0x1311 | 0xfffff | receive | 8 | core 1 DM(0xc0270) 19; core 2 DM(0xc0270) 21; core 1 DM(0xc0298) 19; core 2 DM(0xc0298) 21; core 1 DM(0xb00f0) 19; core 2 DM(0xb00f0) 21; core 1 DM(0xb0118) 19; core 2 DM(0xb0118) 21 |
| SPORT1A | 0x10821f1 | 0x1311 | 0xfffff | receive | 2 | core 1 DM(0xc01bc) 2x40; core 1 DM(0xb003c) 2x40 |
| SPORT1B | 0x10821f1 | 0x1311 | 0xfffff | receive | 2 | core 1 DM(0xc01e4) 2x40; core 1 DM(0xb0064) 2x40 |
| SPORT2A | 0x10821f1 | 0x1311 | 0xfffff | receive | 2 | core 1 DM(0xc020c) 2x40; core 1 DM(0xb008c) 2x40 |
| SPORT2B | 0x20821f1 | 0x1311 | 0xfffff | transmit | 4 | core 1 DM(0xc01a8) 20; core 2 DM(0xc01a8) 20; core 1 DM(0xb0028) 20; core 2 DM(0xb0028) 20 |
| SPORT3A | 0x20821f1 | 0x1311 | 0xfffff | transmit | 8 | core 1 DM(0xc0180) 8; core 2 DM(0xc0180) 12; core 1 DM(0xc0194) 8; core 2 DM(0xc0194) 12 int; core 1 DM(0xb0000) 8; core 2 DM(0xb0000) 12; core 1 DM(0xb0014) 8; core 2 DM(0xb0014) 12 int |
| SPORT3B | 0x821f1 | 0x1311 | 0xfffff | receive | 8 | core 1 DM(0xc0234) 10; core 2 DM(0xc0234) 10; core 1 DM(0xc023e) 10; core 2 DM(0xc023e) 10; core 1 DM(0xb00b4) 10; core 2 DM(0xb00b4) 10; core 1 DM(0xb00be) 10; core 2 DM(0xb00be) 10 |

SEC sources written: 94 (0x1000005)

PORT and DAI registers: `0x31004000` 0x200, `0x31004024` 0x200, `0x31004030` 0x40000, `0x31004080` 0xcc0a, `0x310040a4` 0x8808, `0x310040b0` 0xc0000088, `0x31004100` 0x201, `0x31004124` 0x0, `0x31004130` 0x40001, `0x31004180` 0xfe03, `0x310041a4` 0xfe00, `0x310041b0` 0x0, `0x310c90c0` 0x1ef7bdfc, `0x310c90d4` 0x1ef, `0x310c9100` 0x9084000, `0x310c9104` 0x51cc2c8, `0x310c9118` 0xd000, `0x310c9140` 0x1ce739dc, `0x310c9150` 0x1ce, `0x310c9180` 0x5801db9, `0x310c9188` 0x78000, `0x310c9190` 0x2855c3a, `0x310c91e0` 0x40041, `0x310c91e4` 0x0, `0x310c91e8` 0x1, `0x310c91ec` 0x1041040, `0x310c9300` 0xc0000100, `0x310c9304` 0xfe00004, `0x310c9308` 0xc0000a00, `0x310c930c` 0x4, `0x310c9310` 0x40080, `0x310c9314` 0xc0000

### FX core2

No SPORT DMA channel is set up by this core.

### PNO core1

| Half | SPCTL | MCTL | CS0 | Direction | Units | Buffers (words) |
|---|---|---|---|---|---|---|
| SPORT0A | 0x20821f1 | 0x1311 | 0xfffff | transmit | 2 | core 2 DM(0xb0050) 40; core 2 DM(0xc0050) 40 |
| SPORT0B | 0x10821f1 | 0x1311 | 0xfffff | receive | 2 | core 2 DM(0xb0078) 80; core 2 DM(0xc0078) 80 |
| SPORT1A | 0x20821f1 | 0x1311 | 0xfffff | transmit | 4 | core 2 DM(0xb00c8) 20; core 2 DM(0xb00c8) 20; core 2 DM(0xc00c8) 20; core 2 DM(0xc00c8) 20 |
| SPORT2A | 0x821f1 | 0x1311 | 0xfffff | receive | 2 | core 1 DM(0xb0078) 40; core 1 DM(0xc0078) 40 |
| SPORT3A | 0x30821f1 | 0x1311 | 0xfffff | transmit | 2 | core 2 DM(0xb0000) 2x40 int; core 2 DM(0xc0000) 2x40 int |

SEC sources written: 94 (0x1000005)

PORT and DAI registers: `0x31004000` 0x200, `0x31004024` 0x200, `0x31004030` 0x40000, `0x31004080` 0xcc0a, `0x310040a4` 0x8808, `0x310040b0` 0xc0000088, `0x31004100` 0x201, `0x31004124` 0x0, `0x31004130` 0x40001, `0x31004180` 0xfe03, `0x310041a4` 0xfe00, `0x310041b0` 0x0, `0x310c90c0` 0x0, `0x310c90d4` 0x0, `0x310c9100` 0x34c000, `0x310c9104` 0x383100, `0x310c9140` 0x2108421, `0x310c9150` 0x21, `0x310c9180` 0x60000, `0x310c9188` 0x2800000, `0x310c918c` 0xfc00000, `0x310c9190` 0xb96ac, `0x310c91e0` 0x1000, `0x310c91e8` 0x40, `0x310c91ec` 0x41041

### PNO core2

No SPORT DMA channel is set up by this core.

### ORG core1

| Half | SPCTL | MCTL | CS0 | Direction | Units | Buffers (words) |
|---|---|---|---|---|---|---|
| SPORT0A | 0x20821f1 | 0x1311 | 0xfffff | transmit | 4 | core 1 DM(0xb0050) 16; core 2 DM(0xb0050) 24; core 1 DM(0xc0050) 16; core 2 DM(0xc0050) 24 |
| SPORT1A | 0x10821f1 | 0x1311 | 0xfffff | receive | 2 | core 1 DM(0xb0078) 80; core 1 DM(0xc0078) 80 |
| SPORT1B | 0x10821f1 | 0x1311 | 0xfffff | receive | 2 | core 2 DM(0xb0078) 80; core 2 DM(0xc0078) 80 |
| SPORT2A | 0x30821f1 | 0x1311 | 0xfffff | transmit | 2 | core 1 DM(0xb0000) 2x40 int; core 1 DM(0xc0000) 2x40 int |
| SPORT2B | 0x30821f1 | 0x1311 | 0xfffff | transmit | 2 | core 2 DM(0xb0000) 2x40; core 2 DM(0xc0000) 2x40 |
| SPORT3B | 0x821f1 | 0x1311 | 0xfffff | receive | 4 | core 1 DM(0xb00c8) 20; core 2 DM(0xb00c8) 20; core 1 DM(0xc00c8) 20; core 2 DM(0xc00c8) 20 |

SEC sources written: 90 (0x1000005)

PORT and DAI registers: `0x31004000` 0x200, `0x31004024` 0x200, `0x31004030` 0x40000, `0x31004080` 0xcc0a, `0x310040a4` 0x8808, `0x310040b0` 0xc0000088, `0x31004100` 0x201, `0x31004124` 0x0, `0x31004130` 0x40001, `0x31004180` 0xfe03, `0x310041a4` 0xfe00, `0x310041b0` 0x0, `0x310c90c0` 0x0, `0x310c90d4` 0x0, `0x310c9100` 0x5000000, `0x310c9104` 0x9207, `0x310c9118` 0xa000, `0x310c9140` 0x2108421, `0x310c9150` 0x21, `0x310c9180` 0x3e78000, `0x310c9184` 0x50000, `0x310c9188` 0x3a00000, `0x310c918c` 0x1c, `0x310c91e0` 0x41000, `0x310c91e4` 0x40, `0x310c91e8` 0x1040

### ORG core2

No SPORT DMA channel is set up by this core.

### SY core1

| Half | SPCTL | Direction | Units | Buffers (words) |
|---|---|---|---|---|
| SPORT0A | 0x23c21f0 | transmit | 2 | DM(0x9340a) 40; DM(0x9331a) 40 |
| SPORT0B | 0x23c21f0 | transmit | 2 | DM(0x93432) 40; DM(0x93342) 40 |
| SPORT1A | 0x23c21f0 | transmit | 2 | DM(0x9345a) 40; DM(0x9336a) 40 |
| SPORT1B | 0x23c21f0 | transmit | 2 | DM(0x93482) 40; DM(0x93392) 40 |
| SPORT2A | 0x23c21f0 | transmit | 2 | DM(0x933ba) 40; DM(0x932ca) 40 |
| SPORT2B | 0x23c21f0 | transmit | 2 | DM(0x933e2) 40; DM(0x932f2) 40 |
| SPORT3A | 0x3c21f0 | receive | 2 | DM(0x9355a) 32; DM(0x93582) 8 |
| SPORT3B | 0x3c21f0 | receive | 2 | DM(0x9354a) 16; DM(0x93583) 24 |

DAI and DPI routing (fields that name a pin):

- `SRU_CLK0`: SPORT0_CLK_I <- DAI_PB03_O, SPORT1_CLK_I <- DAI_PB03_O, SPORT2_CLK_I <- DAI_PB03_O, SPORT3_CLK_I <- DAI_PB03_O, SPORT4_CLK_I <- DAI_PB19_O, SPORT5_CLK_I <- DAI_PB19_O
- `SRU_DAT1`: SPORT2_DB_I <- DAI_PB10_O, SPORT3_DA_I <- DAI_PB01_O, SPORT3_DB_I <- DAI_PB10_O, SPORT4_DA_I <- DAI_PB15_O, SPORT4_DB_I <- DAI_PB16_O
- `SRU_FS0`: SPORT0_FS_I <- DAI_PB07_O, SPORT1_FS_I <- DAI_PB07_O, SPORT2_FS_I <- DAI_PB07_O, SPORT3_FS_I <- DAI_PB07_O, SPORT4_FS_I <- DAI_PB20_O, SPORT5_FS_I <- DAI_PB20_O
- `SRU_PIN0`: DAI_PB01_I <- SPORT0_DA_O, DAI_PB02_I <- SPORT0_DA_O, DAI_PB03_I <- SPORT0_CLK_O, DAI_PB04_I <- SPORT2_DB_O
- `SRU_PIN1`: DAI_PB05_I <- SPORT1_DA_O, DAI_PB06_I <- SPORT0_DB_O, DAI_PB07_I <- SPORT1_CLK_O, DAI_PB08_I <- SPORT2_DA_O
- `SRU_PIN2`: DAI_PB09_I <- SPORT1_DB_O, DAI_PB10_I <- SPORT2_DB_O, DAI_PB11_I <- SPORT3_DA_O, DAI_PB12_I <- SPORT3_DB_O

### SMP core1

| Half | SPCTL | Direction | Units | Buffers (words) |
|---|---|---|---|---|
| SPORT0A | 0x20c21f0 | transmit | 2 | DM(0xb2014) 20; DM(0xb2000) 20 |

DAI and DPI routing (fields that name a pin):

- `SRU_CLK0`: SPORT0_CLK_I <- DAI_PB05_O, SPORT1_CLK_I <- DAI_PB07_O, SPORT2_CLK_I <- DAI_PB13_O, SPORT3_CLK_I <- DAI_PB13_O, SPORT4_CLK_I <- DAI_PB19_O, SPORT5_CLK_I <- DAI_PB19_O
- `SRU_FS0`: SPORT0_FS_I <- DAI_PB09_O, SPORT1_FS_I <- DAI_PB08_O, SPORT2_FS_I <- DAI_PB14_O, SPORT3_FS_I <- DAI_PB14_O, SPORT4_FS_I <- DAI_PB20_O, SPORT5_FS_I <- DAI_PB20_O
- `SRU_PIN1`: DAI_PB05_I <- SPORT1_DA_O, DAI_PB06_I <- SPORT0_DA_O, DAI_PB07_I <- SPORT1_CLK_O, DAI_PB08_I <- SPORT1_FS_O
- `SRU_PBEN0`: DAI_PBEN01_I <- SPORT0_DA_PBEN_O, DAI_PBEN02_I <- SPORT0_DB_PBEN_O, DAI_PBEN03_I <- SPORT0_CLK_PBEN_O, DAI_PBEN04_I <- SPORT0_FS_PBEN_O
- `SRU_PBEN1`: DAI_PBEN07_I <- SPORT1_CLK_PBEN_O, DAI_PBEN08_I <- SPORT1_FS_PBEN_O, DAI_PBEN10_I <- SPORT2_DB_PBEN_O

## Implications

- The SEC source of each pass start is no longer a guess: 94 (FX, PNO), 90 (ORG).
- The harness stub for the pass-input words covers too little to be a DMA model: a real one has to fill 80 and 20 words per half.
- `default_routes` stays ASSUMED. The measured route is the firmware route.

## Follow-ups

1. Decode the DAI registers of the 2157x images with the ADSP-2156x/2157x SRU table (CCES header).
2. Trace which half each pass reads, to fix the hop latency.
3. Identify the far end of FX `SPORT3A`.
