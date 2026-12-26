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

## Implications

- Long LLE runs with FX delay lines should be compared under both hand-over laws before any FX result is quoted from the default.
- The SY return constants no longer rest on a listing read alone.

## Follow-ups

- Owner: make `core1` the default hand-over law (changes LLE output; the engine digest pins move).
- A program load sweep for `router.skipped`, the SY census and the comm word test (`ns4-llab` criteria 1 and 4).
- A sounding SY voice for the release bit after go.
- `ns4-lla6` (message latency) was not worked on.
