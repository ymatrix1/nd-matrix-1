# LLE stand-ins checked against the DSP images

- **Checked:** 2026-12-26
- **Sources:** OS v1.66 update and factory restore bank (public downloads, local only, D20); FX, PNO, ORG flat images from `tools/ns4_dsp_ldr.py --sram`, SY and SMP from `tools/ns4_dsp_raw.py --sram`; `crates/nord-lle/tests/lle_image_checks.rs`; `lle_engine_run`; beans `ns4-llab`, `ns4-lla9`, `ns4-lla7`.
- **Question:** which of the LLE stand-ins of [lle-assumptions-audit](lle-assumptions-audit.md) can the images themselves settle?

```bash
NS4_LLE_DIR=<image dir> NS4_NPNO_DIR=<dir of .npno> cargo test --release -p nord-lle --test lle_image_checks -- --nocapture
lle_engine_run --dir <image dir> --ticks 48000 --runs 1 --note-on 2400:60:100 --note-off 24000:60 --dump-msgs <msgs>
# the census with those messages: add NS4_LLE_MSGS=<msgs>
```

## 1. SY voice masks (VERIFIED)

Each row is a PREPARE (`0x1C07CD`) followed 18 passes later by a second state, voices 0, 33 and 55, no sample bound.

| Second state | Idle bit `DM(0x92196 + k/32)` | Release bit `DM(0x9219A + k/32)` |
|---|---|---|
| after PREPARE alone | 0 | 1 |
| idle `0x1C07B0` | 1 | 0 |
| reset `0x1C0794` | 1 | 0 |
| go `0x1C084C` | 0 | 0 |

At boot every idle bit is set (56 voices) and every release bit is clear. `IDLE_STATES`, `BUSY_STATES` and the release clearing states of `dsp_return.rs` match. The model raises the release bit in the tick of PREPARE; the image raises it some passes later, which stays ASSUMED timing.

## 2. FX hand-over counter

| | Core1 (real image) | `FxPeer` default |
|---|---|---|
| Value per pass | 8, 7, 6, 5, 4, 3, 2, 1, 8, ... | 0, 1, ... 7, 1, ... 7 |
| Passes with `value & 7 == 0` (Core2 rebases its pointer triples) | every eighth | pass 0 only |

VERIFIED: Core2 (`0x2425CC..0x2425EE`, short word `0x1212E4`) waits until `peer & 7 == own - 1`, copies the whole peer word to `DM(0xB0141)` and rebases when `peer & 7 == 0`. Fed only Core1's word, it completes 64 passes and its own counter follows. The default stand-in works because it also writes Core2's own counter, and it skips every rebase after the first. The opt-in shared FIR0 (`fx_fir.rs`) already presents the real counter, because with the stand-in the FIR kick is never reached.

`NS4_LLE_FX_PEER=core1` presents `8 - pass % 8` and leaves Core2's counter alone. The default is unchanged. In a 2,000 pass run without messages the pointer words `DM(0xB085E)`, `0xB0860` and `0xB0A6E` differ between the two laws after pass 2; the audible effect with an effect loaded was not measured.

## 3. Sample stroke tables

`parse_strokes` (Rust) over the 38 `.npno` files of the factory bank: 20,008 strokes, all on the page grid, offsets increasing and inside the file.

## 4. Register census

Boot plus the passes of the dumped messages plus 500 idle passes, all eight slots, no fault. `sy` received no message in that run. Accesses outside SRAM, by block (address count):

| Slot | Addresses | Blocks |
|---|---|---|
| `pno1` | 127 | 0x0003xxxx (2), 0x28xxxxxx (2), 0x30ffxxxx (8), 0x3100xxxx (42), 0x3102xxxx (11), 0x3104xxxx (24), 0x3108xxxx (23), 0x310cxxxx (15) |
| `pno2` | 19 | 0x0003xxxx (18), 0x28xxxxxx (1) |
| `org1` | 147 | 0x0003xxxx (18), 0x28xxxxxx (2), 0x30ffxxxx (8), 0x3100xxxx (48), 0x3102xxxx (12), 0x3104xxxx (24), 0x3108xxxx (21), 0x310cxxxx (14) |
| `org2` | 19 | 0x0003xxxx (18), 0x28xxxxxx (1) |
| `sy` | 67 | IOP (below 0x6000) (66), 0x0003xxxx (1) |
| `smp` | 50 | IOP (below 0x6000) (49), 0x0003xxxx (1) |
| `fx1` | 155 | 0x0003xxxx (2), 0x28xxxxxx (3), 0x30ffxxxx (8), 0x3100xxxx (56), 0x3102xxxx (17), 0x3104xxxx (24), 0x3108xxxx (23), 0x310cxxxx (22) |
| `fx2` | 6 | 0x0003xxxx (2), 0x28xxxxxx (3), 0x310cxxxx (1) |

The FX, PNO and ORG core 1 slots program SEC, DMA and serial port registers (`0x3100xxxx` to `0x310Cxxxx`) that the engine only stores and reads back. So "no peripheral model needed" means the slot runs, not that its output is unaffected. The census does not record the external delay window (`0x0800_0000`, served as SDRAM), so row A16 is not bounded by it.

The engine run routed 15,860 messages with `skipped 0`, `counted (no chip) 0`, `bad SMP descriptors 0`.

## 5. Comm index against the images (EMPIRICAL)

Six factory programs on v1.66 (`B3 Jazz Split`, `Astoria Grand`, `Boxxx`, `NS4 Palette`, `String Quintet`, `Mm-Oh Choir Whl`), each replacing the stored record of the EEPROM (`tools/arm_program_load.build_image`), with the boot log; 48,000 ticks with two notes (`Astoria Grand`: 6,000 ticks, one note, `--library` bound).

```bash
lle_engine_run --dir <image dir> --ticks 48000 --runs 1 --note-on 2400:60:100 --note-off 24000:60 --boot-log <log> --volume 127 --dump-msgs <msgs>
python tools/lle_msg_words.py --images <dsp image dir> --matrix <msgs>...
```

A word exists when a data or zero-fill block of the image's loader stream covers it. Unique words of all six runs outside each image (row: node the router sends them to):

| Words of | fx1 | fx2 | pno1 | pno2 | org1 | org2 | sy | smp |
|---|---|---|---|---|---|---|---|---|
| `fx1` | **0** | 50 | 863 | 259 | 28 | 263 | 588 | 2090 |
| `fx2` | 0 | **0** | 862 | 259 | 28 | 263 | 673 | 1943 |
| `pno1` | 2440 | 2440 | **0** | 197 | 197 | 197 | 502 | 1872 |
| `pno2` | 10398 | 10398 | 1067 | **0** | 0 | 0 | 15879 | 16982 |
| `org1` | 3072 | 3072 | 1067 | 0 | **0** | 0 | 4613 | 5716 |
| `org2` | 10398 | 10398 | 7433 | 6366 | 0 | **0** | 27145 | 28248 |
| `sy` | 6 | 6 | 7 | 5 | 5 | 5 | **5** | 5 |
| `smp` | 23 | 101 | 25 | 7 | 7 | 7 | 7 | **7** |

* Comm 0, 1 and 2 (FX, PNO, ORG): no word of 609,000 routed messages (all nodes, repeats included) lies outside its own image. The PNO core 1 and FX Core1 words do not fit the other chips. PNO core 2 and ORG share a layout, so the table does not tell comm 1 core 2 from comm 2.
* SY and SMP: the words at `0x0400_0000` and above are not image words. The first word of an SY or SMP pair is `[opcode:4 | address:28]` ([sy-smp-audio](sy-smp-audio.md) s2): `0x0400_xxxx` and `0x0800_xxxx` are opcode 0 stores into the external banks (bank 1 and bank 2 of `periph/smpflash.rs`), which no loader stream holds, and `0x9000_0000` and `0xA000_0000` are commands 9 and 10 that call a handler and name no word. **2026-12-27:** `tools/lle_msg_words.py` decodes this and checks only the internal words. On three runs (Velvet Grand bound, Oo Pad Whl with its choir sample, B3 with eight keys) every checked word of all eight nodes lies in its image (0 outside; SY 5 external stores, SMP 5 external stores and commands 9 and 10), and the SMP refill reports `descriptors 3, law ok 3`.

Flow control (`lle_engine_run --flow-comm`, `machine/flow.rs`; run without `--boot-log`, so every message comes from this ARM). `Astoria Grand`, library bound, one note, 6,000 ticks:

| Comm at `0xC006CA48` | Calls | with `r1 = 1` | Path 1 messages of that comm |
|---|---|---|---|
| 4 (SMP) | 2,017 | 2,011 | 2,011 |

The other six calls pass `r1 = 2` and are followed by an SPI read, not a message. The SMP messages include the 2 stroke descriptors, both law ok (`SMP refill: descriptors 2, law ok 2`). So the SMP page descriptors are sent with the comm 4 flow state. The fake comm objects are the harness's own, so this shows which table entry the sender uses, not the board wiring.

## 6. Census with messages in every slot, and a long run

The `every_slot_runs_under_the_access_census` test now replays each message at the pass number the dump records (before, it packed 8 messages per pass, which stops `sy` and `smp` with these dumps). With each of the six dumps of s5 all eight slots run without a failed pass. Addresses outside SRAM: `pno1` 127, `pno2` 19, `org1` 147, `org2` 19, `sy` 68 to 70 (67 without messages), `smp` 51 to 53 (49 to 50), `fx1` 155, `fx2` 6. So FX and SY program no more registers with messages than s4 lists for the boot, apart from a few in `sy`.

One long run (`NS4 Palette`, 240,000 ticks = 10 s, 17 notes, two program changes, `--sample`): 150,944 ARM messages, SY 770, `skipped 0`, `counted (no chip) 0`, `bad SMP descriptors 0`.

## 7. FX ping selectors, completion count, delay window (bean `ns4-lla9`)

```bash
NS4_LLE_DIR=<image dir> NS4_LLE_MSGS=<dump> cargo test --release -p nord-lle --test lle_handshake_checks -- --nocapture
NS4_LLE_DIR=<image dir> NS4_LLE_MSGS=<dump> cargo test --release -p nord-lle --test lle_image_checks every_slot -- --nocapture
```

**Ping selectors (VERIFIED, listing test).** Each FX core's selector has one direct store, in a service routine: `R0 = DM(0x31022204); DM(selector) = R0` (Core1 `DM(0xC0450)`, Core2 `DM(0xC03D3)`). `0x31022204` is the start address register of DMA channel 4, and the value compared with, `0x28300830`, is the address of one receive block in the FX Core1 L2 descriptor list. So on the chip the selector follows the DMA. The harness writes the ping value before every pass, which stays ASSUMED. Stores through an index register are not excluded.

**`DM(0x3E021)` (VERIFIED on the core model).** `R0 = DM(0x3E021); DO (PC,3) UNTIL LCE, LCNTR = R0` at `0x12717C..0x12717F`; the body is the one word at `0x127182`, a Type 20a instruction with no push, pop or flush bit. It names no register and no address. 316 ORG Core2 passes with the boot and note messages:

| Count | Result |
|---|---|
| 1 | reads in passes 19, 49, 76 (with this message dump) |
| 2 | 1 instruction more per read; 7 SRAM words differ, all in the cycle statistics `DM(0xC2C6C..0xC2C83)` |
| 0 | the model faults at the loop (`LCNTR = 0`); what the chip does with it is not checked here |

What the loop does on hardware (for example waiting on the transfers) is not known, because the model gives the Type 20a word no effect.

**Delay window (EMPIRICAL).** The census now records every address above the internal memory. Sweep: 16 factory programs (every 24th of the bank by path), `--fx-reverb` cycling types 0 to 11, plus four runs with a program change after a note; 10,000 idle passes after the messages. FX, PNO and ORG cores reached only the window, the other core's L1 words (`0x0A......`) and the byte-addressed system space.

| Core | Window words touched |
|---|---|
| FX core 1 | `0x0800_4000..=0x0801_CFFF` |
| PNO core 1 | `0x0800_2000..=0x0801_119C` (2 of 16 programs) |
| FX core 2, ORG cores, PNO core 2 | none |

FX core 2's reverb lines (`0x0802_0000..`, loader constants in `sdram.rs`) were never driven, so their part of the bound rests on those constants. Three of the 16 runs with `--fx-reverb` stopped at tick 126 with `fx1: pass 63 did not return to the poll loop` (they run without the switch); their census used the dump without it.

## Implications

- Long LLE runs with FX delay lines should be compared under both hand-over laws before any FX result is quoted from the default.
- The SY return constants no longer rest on a listing read alone.

## Follow-ups

- Owner: make `core1` the default hand-over law (changes LLE output; the engine digest pins move).
- A bank wide program sweep for `router.skipped`.
- A sounding SY voice for the release bit after go.
- Message latency (`ns4-lla6`): [arm-dsp-wire](arm-dsp-wire.md).
