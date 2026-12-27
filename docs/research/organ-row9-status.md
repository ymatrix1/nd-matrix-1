# Organ row 9: what is left after D1827

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 update file (`NS4_WAVE_TABLES`), `main` at `d4809a32`, release `ns4 bench`. Earlier results are linked, not re-run.
- **Question:** which parts of [audio-remaining](audio-remaining.md) row 9 (B3 processor, scanner, Leslie) are still open?

## 1. Status by item

| Row 9 item | State on `main` | Evidence |
|---|---|---|
| Scanner flip | Done with an OS update file | [D1827](../decisions/D1827-b3-firmware-scanner-by-default-with-an-os-update-file.md) |
| Hand written equations for the generated Leslie files | Done | `fx/fw_leslie_eq_*.rs`, bean `ns4-swb2` (completed) |
| Percussion step 12 to 14 dB over the LLE | Mostly explained | [organ-percussion-soft-dry](organ-percussion-soft-dry.md): the old LLE runs dropped the recall words, and the native Soft dip is off since D1598a |
| Percussion line against the LLE | Open | Same note s2: the harmonic column of on minus off still differs (`B3 Old Forest` +11.0 LLE, +17.5 native, +16.8 processor stage). The partial itself is within about 4 dB at 0 and 50 ms (s3) |
| B3 processor flip | Open | Block cost below. D1827: the processor path does not beat the scanner sections on colour (0.87 against 0.31 dB, rotary off) |
| Firmware Leslie flip | Open | Block cost below; drive colour on 4 programs ([organ-census](organ-census-2026-12-26.md) s4) |
| Single note and percussion recordings | Open | Needs a hardware recording |

## 2. Block cost

`ns4 bench`, 1,500 blocks of 128 frames at 48 kHz, pinned to one core of a shared cloud VM (Xeon 2.30 GHz). 15 rounds with the scenarios interleaved. p50 per block in ms. EMPIRICAL (run).

| Scenario | median of p50 | lowest p50 | lowest minus `typical` lowest |
|---|---:|---:|---:|
| `typical` (no firmware organ or Leslie) | 0.736 | 0.708 | 0 |
| `organ-b3-scanner-only` | 0.751 | 0.741 | +0.03 |
| `organ-leslie` | 0.879 | 0.858 | +0.15 |
| `organ-b3-fast` (processor, fast f64) | 0.894 | 0.877 | +0.17 |
| `organ-b3` (processor) | 1.238 | 1.223 | +0.52 |
| `organ-b3-exact` (processor and scanner) | 1.245 | 1.225 | +0.52 |

The budget is 0.8 ms ([PRD](../PRD.md)). `typical` leaves under 0.1 ms of it on this host, so the host cannot decide the budget for the reference machine.

## Implications

- No porting is left for the Leslie sections or the scanner. What keeps the Leslie and the processor opt-in is CPU time and, for the processor, little measured gain over the scanner sections.
- The percussion harmonic difference is not attributed. No constant was changed.

## Follow-ups

1. Measure the block cost on the reference machine.
2. Attribute the percussion harmonic line: compare the drawbar line at that pitch, percussion off, LLE against the processor stage (`lle_engine_run --keep-boot-ports`).
