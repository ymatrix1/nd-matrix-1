# LLE as a live backend: speed and allocations

- **Checked:** 2026-12-26
- **Sources:** OS v1.66 update (public download, `tools/nord_os_urls.py`), unpacked with `ns4 inspect --unpack`, `tools/ns4_dsp_images.py`, `ns4_dsp_ldr.py` (FX, PNO, ORG) and `ns4_dsp_raw.py` (SY, SMP); `lle_engine_run`; a temporary counting-allocator harness over `LleEngine::process_block` (not committed). One shared 4 vCPU cloud container, one run each, so orders of magnitude only.
- **Question:** can the LLE run inside an audio callback, and if not, what does a live backend need?

## 1. Speed (virtual time against wall time)

All eight chips loaded, one key, no stored program (the output is silent; the work is the same order).

| Run | Times slower than real time |
|---|---|
| `lle_engine_run --fx-routing firmware --ticks 4800` (interp, baseline ARM, 1 thread) | 45.8 |
| the same with the default routing | 47.6 |
| `--sharc-tier uop --arm-tier sb --dsp-threads 4 --ticks 24000 --warmup 4800` | 31.6 |
| `process_block`, 5,120 frames at 48 kHz, interp (idle, key, held) | 65, 61, 50 |
| plugin live engine (`live_engine::tests`, superblock ARM, uop, 1 thread, 1,024 frames) | 28.3 |

The DSP passes are over 90 % of the wall time.

## 2. Allocations inside `process_block`

| ARM side | Allocator calls |
|---|---|
| `FakeArm`, mailbox and sample chips (`tests/engine_no_alloc.rs`) | 0 |
| real `Arm0`, all chips, 5,120 frames | about 5,100 (41.9 MB), idle and with a key alike |

The stack of the first calls is `Machine::run_cached` -> `decode_page` -> `cpu/predecode::build_page`: `nord-arm` allocates an 8 KiB predecode page again during the timer interrupt. Only the first calls were traced.

### After predecode page reuse (checked 2026-12-27)

Method: a temporary counting-allocator test (not committed) on the v1.66 images, all chips, default routes, `process_block` at 48 kHz in blocks of 256 after a 1,024-frame warm-up, every call grouped by its stack. One 4 vCPU cloud container.

| ARM tier, run | Frames per phase | Allocator calls before | after |
|---|---|---|---|
| `Baseline` (default): idle, key, held | 5,120 | 5,118 to 5,123, all from `build_page` | 0 |
| `Baseline`: note off and on inside the counted region, then 400 blocks | 102,400 | not run | 0 (102,404 page decodes, 5 pages first run after the boot) |
| `Superblock`: idle, key, held | 5,120 | not run | 8,780 to 9,115 (2.0 to 2.5 MB), trace building (`sb/trace::build_flipped` and the lowerers) |

* Engine digest and ARM state hash after the four 5,120-frame phases are equal before and after (`Baseline`).
* Wall time of the engine is unchanged within the noise (8.6 to 11.5 s per 5,120 frames on both sides, three runs each): the DSP passes dominate.
* ARM alone, a loop that stores into its own page every 24 instructions, 100,000 re-decodes, best of 7: 8.1 us per loop pass before, 6.7 us after.
* `Arm0` holds 64 spare page buffers (`SPARE_CODE_PAGES`), so up to 64 new code pages after the boot do not allocate.

### The routes `lle_engine_run` uses by default (checked 2026-12-30)

Method: a temporary counting-allocator test (not committed) grouping calls by stack, v1.66 images, an `Astoria Grand` store, `process_block` at 48 kHz in blocks of 256, 5,120 frames per phase after a warm-up.

| Configuration | Allocator calls per 5,120 frames, before | after |
|---|---|---|
| `Baseline` ARM, interpreter, IIR accelerator on | about 9,250 (`iir_accel.rs`) | 0 |
| the same without the accelerator, firmware routing, FX FIR, PRU0 delay, SMP refill, live return | about 67,000: `fw_route` hooks, PRU0 frames, window write log; 6 at a note off (refill watcher map, ARM warning text) | 0 |
| uop DSP tier (never measured before) | 0 | 0 |
| superblock ARM tier | 8,000 to 11,400, trace building | unchanged |

The first two rows are held by `crates/nord-lle/tests/process_block_fw_no_alloc.rs` (both together). Digests of ten `lle_engine_run` runs (piano, organ, synth, organ with reverb, half FX rate) are equal before and after the routing change (VERIFIED, run, not committed).

### Superblock tier: the re-layout loop (checked 2026-12-30)

A trace that reaches 64 entries with a hot guard is rebuilt with that branch flipped. The new trace reached 64 entries in turn and was rebuilt for its own hot guards, without the earlier flips, so it went back and forth for ever: 17,181 re-layouts in 96,000 ticks of ARM alone (v1.66, `Astoria Grand` store), and no trace dropped because its code changed. A re-laid trace now starts its entry count at the re-layout point, so it keeps its layout (`run/build.rs`, test `a_re_laid_trace_starts_past_the_re_layout_point`).

| Measure (VERIFIED, run; temporary instrumentation not committed) | before | after |
|---|---:|---:|
| Traces built per 2,400 ARM ticks, steady state | about 430 | 0 to 2 after 36,000 ticks, 10 to 26 before |
| Allocator calls per 5,120 frames of `process_block`, superblock ARM, default routes | 8,000 to 11,400 | 94 to 402 |
| Traces built in a 6,000 tick `lle_engine_run` (8 runs) | 1,903 to 2,785 | 928 to 1,540 |
| ARM wall time of those runs | 1,549 to 1,696 ms | 1,464 to 1,630 ms |

Digests of the eight runs (piano, organ, synth, organ with reverb) are equal to the baseline ARM tier before and after. In these runs the baseline tier spends less ARM time than the superblock tier (1,380 to 1,538 ms; one shared container, one run each, orders of magnitude only). The calls left are trace builds for code that gets hot later.

## Implications

- The LLE cannot run in an audio callback. It needs a worker thread, a ring to the callback and silence on underrun.
- Even on a worker thread it produces a small fraction of the frames a host consumes, so live play is not usable on this class of machine.
- `process_block` is allocation free over the tested doubles and, on the default ARM tier, with `Arm0` and the routes of the table above. The superblock ARM tier, which the plugin's live engine uses, still allocates.

## Follow-ups

- Preallocate or bound the trace building of the superblock ARM tiers (bean `ns4-lle5`).
- The worker-thread backend is in the plugin behind the cargo feature `lle` ([lle-io](../specs/lle-io.md)).
- 2026-12-27: the backend fills the program store from the user's `.ns4b` ([lle-io](../specs/lle-io.md), live program store). The speed table above was not repeated with a stored program; one run of `live_engine::tests` on a loaded container gave 61x.
- Repeat the speed table on a desktop host with a stored program.
