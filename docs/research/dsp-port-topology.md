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

The descriptors name memory, not the far end of a wire. Every row below now has firmware support; only the PCB nets and which ORG strip core lands on FX `SPORT1A` vs `1B` stay in OQ105.

| Transmitter (words per half) | Receiver (words per half) | Tag |
|---|---|---|
| Strips: PNO `SPORT3A` core 2 `DM(0xB0000)` 80, ORG `SPORT2A` core 1 80, ORG `SPORT2B` core 2 80 | FX `SPORT1A` `DM(0xC01BC)`, `1B` `DM(0xC01E4)`, `2A` `DM(0xC020C)`, 80 each (2 data pins each) | EMPIRICAL for PNO core 2 = block 2 (`+0x50`, `lle-core-alias.md`, `lle-fx-routing.md` s3); FX sums blocks 0 and 1 symmetrically (`0x121394..0x121694`, `sample-sy-slots.md`:80), so swapping ORG core 1 and core 2 cannot change FX output (PCB net is OQ105) |
| SY1SY2 `SPORT0A..2B`, 6 x 40 | PNO `SPORT0B` core 2 `DM(0xB0078)` 80, ORG `SPORT1A` core 1 80, ORG `SPORT1B` core 2 80 (2 data pins each) | EMPIRICAL ([lle-fx-routing](lle-fx-routing.md) s5); the order of the pairs ASSUMED |
| SMP `SPORT0A` 20 | FX `SPORT3B`, 40 words over both cores (two SMP blocks, 1 data pin) | EMPIRICAL (s6 of the same note) |
| PNO `SPORT0A` 40 and ORG `SPORT0A` 16 + 24 (`DM(0xB0050)` / `0xC0050`) | SY1SY2 `SPORT3A` (32 + 8 = 40) and `SPORT3B` (16 + 24 = 40) (1 data pin each) | VERIFIED split and pitch-word producer ([sy-pitch-sport3](sy-pitch-sport3.md)); corrects an earlier word-count-only guess that paired these with FX `SPORT0B` |
| FX `SPORT2B` 20 + 20 (`DM(0xC01A8)` / `0xB0028`, 1 data pin `PB11`) | PNO `SPORT2A` core 1 `DM(0xB0078)` 40 (To Rotary, 1 data pin `PB15`) | EMPIRICAL ([lle-piano-to-rotary](lle-piano-to-rotary.md), pc `0x12593A` adds `k` and `k+20`) |
| PNO `SPORT1A` (core 2 `DM(0xB00C8)` x 2 / `0xC00C8` x 2, 20 + 20 = 40, 1 data pin `PB03`) | ORG `SPORT3B` (core 1 `DM(0xB00C8)` 20, core 2 `DM(0xB00C8)` 20, 1 data pin `PB11`) | EMPIRICAL producer/consumer match (`PNO1` `0x2421ec..0x242206` writes `0x0A2B00C8` / `+0x12` via `DM(0xB0159)`/`DM(0xB015A)`; `PNO2`, `ORG1` and `ORG2` run the identical `DM(0xB2EF8)` reader; board net stays ASSUMED, OQ105; corrects the earlier word-count guess pairing `FX SPORT2B` with `ORG SPORT3B`) |
| FX `SPORT3A` TX (`DM(0xC0180)` / `0xB0000`, 8 + 12 = 20 per slot, 1 data pin `PB04`) | ARM EDMA / PRU0 delay memory rings (`0xC1C00000`, `0xC1E00000`) | VERIFIED ([lle-pru-delay](lle-pru-delay.md) s1: PRU0 delay lines out, two 20-word slots per pass) |
| ARM EDMA / PRU0 delay taps (38 words) | FX `SPORT0B` RX (`DM(0xC0270)` / `0xC0298`, 19 + 21 = 40 per slot, 2 data pins `PB05`/`PB03`) | VERIFIED ([lle-pru-delay](lle-pru-delay.md) s1: PRU0 delay taps in; core 1's 19 words match exactly) |

The DAC ring is FX core 1 `SPORT0A`, `DM(0xC0430)` / `DM(0xC0440)`, 16 words (VERIFIED descriptors; that it feeds the converter is D482's reading). Every SPORT on FX, PNO and ORG is now paired.

FX core 1 to core 2 needs no SPORT: the FX receive rings write core 2's memory directly.

## 4. The "DMA-filled pass-input words"

`runner/system.rs` re-stores `DM(0xB0078)` (20 words) and `DM(0xB00C8)` (12 words) of ORG core 2 before each pass. From the rings of ORG core 1:

| Range in the stub | Ring that fills it | Size in the ring |
|---|---|---|
| `DM(0xB0078)`, 20 words | `SPORT1B` receive, core 2, pong `DM(0xC0078)` (the SY frame) | 80 words per half |
| `DM(0xB00C8)`, 12 words | `SPORT3B` receive, core 2, pong `DM(0xC00C8)` | 20 words per half |

Both ranges of the stub are therefore shorter than the DMA blocks and cover only the ping half (VERIFIED). The stub changes no value, so no error bound follows from this note. In the LLE engine, `0xB0078` is fed by `fw_route::sy` and `0xB00C8` is fed opt-in by `NS4_LLE_PNO_TO_ORG=1` below.

**What `ORG` reads from `DM(0xB00C8)` (2026-12-29, EMPIRICAL reading of `sharc-disasm` on `ORG/core1_sram.bin` and `ORG/core2_sram.bin`).** Both cores load `I2`/`I1` from `DM(0xB2EF8)` (`0xB00C8`/`0xC00C8`) in two places (core 2 `0x24e5fc`, `0x24e86e`; core 1 `0x24e632`, `0x24e8a4`):

- **Words `0..11`**: synth LFO phases and second per-LFO inputs (`org-dsp-map.md:53-54`, `synth-lfo-law.md` s1), passed in pairs (`DM(0, I2)` -> `R10`, `DM(6, I2)` -> `R11`, etc.) to the module list at `0xC13A6` (`CALL (M8, I8)`), with `R15 = -31` and `R14 = 29`.
- **Words `12..17`**: copied to `DM(0xC1E32, 0xC1E3C, 0xC1E46, 0xC1E50, 0xC1E5A, 0xC1E64)` (stride `0x0A`) and converted as **`Q1.30` fixed-point** (`FLOAT ... BY -30`) before `ABS(F) -> F*(F + offset)`.

**Why `FX SPORT2B` is not the sender (2026-12-29, EMPIRICAL).** `FX SPORT2B` (`DM(0xC01A8)`) carries **IEEE-754 `f32`** To Rotary audio in words `0..1` (`3d7be401 3d450ce4` on `Rotor Clav`, `PNO1` `pc 0x12593A` in [lle-piano-to-rotary](lle-piano-to-rotary.md)) and zeros in words `2..19`, whereas `ORG SPORT3B` words `12..17` are read as `Q1.30` fixed-point. Disassembly of `PNO/core1_sram.bin` (`0x2421ec..0x242206`) and `PNO/core2_sram.bin` (`0x24bc5a..0x24bc8c`, `0x24e606`, `0x24e878`) resolves the sender: `PNO core 1` computes `DM(0xB0159) = 0x0A200000 + DM(0xB00E5) + 0x50` (`0x0A2B00C8` / `0x0A2C00C8`, PNO core 2's `0xB00C8` / `0xC00C8`) and `DM(0xB015A) = +0x12` (the last 2 words). **`PNO SPORT1A`** transmits that 20-word block twice (`core 2 DM(0xB00C8) 20; core 2 DM(0xB00C8) 20`) to **`ORG SPORT3B`** (`core 1` and `core 2` `DM(0xB00C8)` 20 each), so all three synth voice cores (`PNO2`, `ORG1`, `ORG2`) receive the same 20-word block at `DM(0xB2EF8)`. **To Rotary plays no part in `ORG SPORT3B`:** the missing feed affects any program with active `ORG` synth voices.

```bash
target/release/sharc-disasm DIR/PNO/core1_sram.bin 0x2421ec 0x242240
target/release/sharc-disasm DIR/PNO/core2_sram.bin 0x24bc54 0x24bca0
target/release/sharc-disasm DIR/PNO/core2_sram.bin 0x24e5d0 0x24e680
target/release/sharc-disasm DIR/PNO/core2_sram.bin 0x24e872 0x24e8a0
target/release/sharc-disasm DIR/ORG/core1_sram.bin 0x24e632 0x24e660
target/release/sharc-disasm DIR/ORG/core1_sram.bin 0x24e8a4 0x24e8d4
target/release/sharc-disasm DIR/ORG/core2_sram.bin 0x24e5fc 0x24e660
target/release/sharc-disasm DIR/ORG/core2_sram.bin 0x24e868 0x24e920
```

**Opt-in engine path (`NS4_LLE_PNO_TO_ORG=1`, default off).** `nord_lle::fw_route` forwards `PNO core 2 DM(0xB00C8)` / `0xC00C8` (20 words each) to both `ORG core 1` and `ORG core 2` right after `PNO core 1`'s window writes. On `12dB Sweep` (36-note chord, 6,000 ticks, `--fx-routing firmware --fx-reverb off --keep-boot-ports --volume 127`, no SY/SMP, no To Rotary):

| Signal | Off (baseline) | `NS4_LLE_PNO_TO_ORG=1` | Delta |
|---|---:|---:|---:|
| `org1` `0xB00C8` | `0` | live `pno2` words (`869c4500 750c8a00 ...`) | matches `pno2` |
| `org2` `0xB00C8` | `0` | live `pno2` words (`869c4500 750c8a00 ...`) | matches `pno2` |
| `org1` block 0 to FX1 | `1.254096` | `1.244447` | -0.07 dB |
| `org2` block 1 to FX1 | `1.842534` | `1.845285` | +0.01 dB |
| `host` peak | `0.272603` | `0.270034` | -0.08 dB |
| `host` rms | `0.060208` | `0.057136` | -0.45 dB |
| `host` digest | `38af5c53adcdf661` | `f873289f9d569d4a` | changed |

`pno1`, `pno2`, and `fx2` digests stay unchanged. Default stays off so no default sound or digest changes. (An earlier synthetic `0.75f` injection into `org1`/`org2` `DM(0xB00C8)` was run under the rejected `FX SPORT2B` hypothesis and is superseded by the table above.)

## 5. Not settled

| Item | State |
|---|---|
| DAI pin routing of FX, PNO, ORG | **Decoded 2026-12-29** from the local CrossCore Embedded Studio 2.12.1 headers (`sruSC573.h`, `sys/ADSP_21571.h`), zero uncovered bits (section 6.1). FX core 1 is the board's `PCG0` clock master: `PCG0_CTLA` (`CLKA_DIV=4`, `FSA_DIV=256`, 64 bit clocks/frame, `PWA=128`, `PHASE=254`) drives `SPT0_A` (DAC TX), `PB18` (`CLKA`), `PB17` (`FSA`); `PCG0_CTLB` (`CLKB_DIV=4`, `FSB_DIV=2560`, 640 bit clocks/frame = 20 x 32-bit slots, `PWB=4`, `SYNC1` bits 18/19 `CLKBSRC=1`, `FSBSRC=1`) drives `PB01` (`CLKB`) and `PB02` (`FSB`). All 7 TDM half-ports on FX (including `SPORT3A`) take `CLK <- PB16`, `FS <- PB15`; all 8 half-ports on PNO and ORG take `CLK <- PB01`, `FS <- PB02`. The 12 `PORT` registers at `0x31004000` are equal across all three core 1 images |
| Board wiring (which pin reaches which chip) | No schematic; OQ105 |
| Hop latency | Answered 2026-12-27: two periods per chip to chip hop, on the assumption that all rings switch halves together ([dsp-pass-phase](dsp-pass-phase.md) s2). `AudioBus` keeps one tick |
| Phase of FX against tone passes | Each chip is started by its own transmit ring; inside each chip every TDM port shares one clock and frame sync (section 6.1). The PCB net tying FX `PB01`/`PB02` to FX `PB16`/`PB15`, PNO `PB01`/`PB02` and ORG `PB01`/`PB02` is still inferred (OQ105) |
| `default_routes` | Unchanged (library digests pinned by `tests/default_digest.rs`). Its `fx1 -> fx2`, `fx2 -> host` and all-into-`fx1` stereo-frame shape cannot express the 2D split strips; `--fx-routing firmware` (D482, `lle_engine_run` default since D1751) is the route that does |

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

## 6.1 Decoded DAI0/SRU and PCG0 routing (2157x core 1 images)

EMPIRICAL decode (no script committed in the repo): each register word in section 6 was masked using the field shifts and group widths from `sruSC573.h` (A=5, B=6, C=5, D=7, E=5, F=6, G=5) and register addresses/bitfields from `sys/ADSP_21571.h` in CrossCore Embedded Studio 2.12.1. Zero uncovered non-zero bits across all three chips. Fields with code 0 are omitted (`DAI0_PB01_O` for clocks, default inactive for others).

### FX core 1

- **Clocks & FS (`DAI0_CLK0`, `CLK5`, `FS0`, `FS4`):** `SPT0_ACLK_I <- PCG0_CLKA_O`, `SPT0_AFS_I <- PCG0_FSA_O`. All seven other SPORT half-ports (`SPT0_B`, `SPT1_A/B`, `SPT2_A/B`, `SPT3_A/B`) take `CLK <- DAI0_PB16_O` and `FS <- DAI0_PB15_O`.
- **Outputs (`DAI0_PIN0/2/4`, `PBEN0/2/3 = HIGH`):** `PB01 <- PCG0_CLKB_O`, `PB02 <- PCG0_FSB_O`, `PB04 <- SPT3_AD0_O` (TX 8+12), `PB11 <- SPT2_BD0_O` (TX 20+20, To Rotary bus), `PB17 <- PCG0_FSA_O`, `PB18 <- PCG0_CLKA_O`, `PB19 <- SPT0_AD1_O` (DAC), `PB20 <- SPT0_AD0_O` (DAC).
- **Inputs (`DAI0_DAT0/1/6`):** `SPT0_BD0 <- PB05`, `SPT0_BD1 <- PB03` (RX `0xC0270`, 80 words/half); `SPT1_AD0 <- PB10`, `SPT1_AD1 <- PB09` (RX block 0, 80); `SPT1_BD0 <- PB12`, `SPT1_BD1 <- PB13` (RX block 1, 80); `SPT2_AD0 <- PB08`, `SPT2_AD1 <- PB06` (RX block 2, 80); `SPT3_BD0 <- PB14` (RX SMP, 40).
- **PCG0:** `CTLA0=0xC0000100` (`CLKEN=1`, `FSEN=1`, `FSDIV=256`), `CTLA1=0x0FE00004` (`CLKDIV=4`, `FSPHASELO=254`), `CTLB0=0xC0000A00` (`CLKEN=1`, `FSEN=1`, `FSDIV=2560`), `CTLB1=0x00000004` (`CLKDIV=4`, `FSPHASELO=0`), `PW1=0x00040080` (`FSA=128`, `FSB=4`), `SYNC1=0x000C0000` (`CLKBSRC=1`, `FSBSRC=1`).

### PNO core 1

- **Clocks & FS (`DAI0_CLK0`, `CLK5`, `FS0`, `FS4`):** All eight SPORT half-ports (`SPT0_A/B`..`SPT3_A/B`) take `CLK <- DAI0_PB01_O` (code 0) and `FS <- DAI0_PB02_O` (code `0x1`).
- **Outputs (`DAI0_PIN0/2/3/4`, `PBEN0/2/3 = HIGH`):** `PB03 <- SPT1_AD0_O` (TX 20+20, `DM(0xB00C8)` x 2 to `ORG SPORT3B`), `PB12 <- SPT0_AD0_O` (TX 40, pitch words), `PB16 <- LOW` (code `0x7e`), `PB17 <- SPT3_AD0_O`, `PB18 <- SPT3_AD1_O` (TX strip, 80), `PB19 <- SPT3_BD0_O` (no DMA ring in table).
- **Inputs (`DAI0_DAT0/1`):** `SPT0_BD0 <- PB13`, `SPT0_BD1 <- PB14` (RX SY, 80); `SPT1_BD0 <- PB05`, `SPT1_BD1 <- PB04` (no DMA ring in table); `SPT2_AD0 <- PB15` (RX To Rotary, 40).

### ORG core 1

- **Clocks & FS (`DAI0_CLK0`, `CLK5`, `FS0`, `FS4`):** All eight SPORT half-ports (`SPT0_A/B`..`SPT3_A/B`) take `CLK <- DAI0_PB01_O` (code 0) and `FS <- DAI0_PB02_O` (code `0x1`).
- **Outputs (`DAI0_PIN0/1/2/3`, `PBEN0/1/2 = HIGH`):** `PB03 <- SPT2_BD0_O`, `PB04 <- SPT2_BD1_O` (TX core 2 strip, 80); `PB07 <- SPT0_AD0_O` (TX 16+24, pitch words); `PB12 <- SPT2_AD1_O`, `PB13 <- SPT2_AD0_O` (TX core 1 strip, 80).
- **Inputs (`DAI0_DAT0/1/6`):** `SPT1_AD0 <- PB06`, `SPT1_AD1 <- PB08` (RX core 1 SY, 80); `SPT1_BD0 <- PB09`, `SPT1_BD1 <- PB10` (RX core 2 SY, 80); `SPT3_BD0 <- PB11` (RX `0xB00C8`, 20+20).

Every 80-word/half ring uses two data pins (40 words/pin/half = 2 TDM frames of 20 slots); every 40-word/half ring uses one data pin.

### `PORTA..D` pin-mux registers (identical across FX, PNO and ORG core 1)

| Port | `FER` pins `(pin: mux)` | `INEN` pins |
|---|---|---|
| `PORTA` (`0x31004000`) | `9:1` | `9` |
| `PORTB` (`0x31004080`) | `1:2`, `3:2`, `10:0`, `11:0`, `14:0`, `15:3` | `3, 11, 15` |
| `PORTC` (`0x31004100`) | `0:1`, `9:1` | none |
| `PORTD` (`0x31004180`) | `0:0`, `1:0`, `9..15:0` | `9..15` |

## Implications

- The SEC source of each pass start is no longer a guess: 94 (FX, PNO), 90 (ORG).
- The harness stub for the pass-input words covers too little to be a DMA model: a real one has to fill 80 and 20 words per half.
- `default_routes` stays ASSUMED. The measured route is the firmware route.

## Follow-ups

1. ~~Decode the DAI registers of the 2157x images~~ done 2026-12-29 from CCES 2.12.1 headers (section 6.1).
2. ~~Trace which half each pass reads, to fix the hop latency~~ done 2026-12-27 ([dsp-pass-phase](dsp-pass-phase.md)).
3. Confirm the PCB nets tying FX `PCG0` outputs to the chips' clock/FS inputs and which ORG strip core goes to FX `SPORT1A` vs `1B` (OQ105). (FX `SPORT3A` and `SPORT0B` are already proven as the PRU0 delay lines out and taps in, `lle-pru-delay.md` s1.)
4. ~~Wire `PNO SPORT1A` into `fw_route` as an opt-in path and measure its effect~~ done 2026-12-29 (`NS4_LLE_PNO_TO_ORG=1`, s4).
