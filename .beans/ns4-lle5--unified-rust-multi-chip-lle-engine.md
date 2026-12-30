---
# ns4-lle5
title: 'Unified Rust multi-chip LLE engine (ARM0 + 5 DSP images)'
status: in-progress
type: task
priority: normal
created_at: 2026-11-23T21:40:00Z
updated_at: 2026-12-30T22:00:00Z
parent: ns4-lle1
blocked_by:
    - ns4-lle2
    - ns4-lle4
---

## Context
Once ARM0 runs in Rust (`ns4-lle2`), SHARC JIT/AOT meets real-time speed (`ns4-lle3`), and the inter-chip audio bus + SDRAM work (`ns4-lle4`), all six processors need to run together inside a single lock-free, real-time-safe Rust engine crate/module.

## Higher Goal
A single Rust `LleEngine` loads the user's OS update file and `.ns4b` backup at startup and renders real-time 48 kHz stereo audio with zero heap allocations or mutex locks inside `process_block()`.

## Acceptance Criteria
- [x] Create a unified Rust `LleEngine` combining ARM0 (`ns4-lle2`), all 5 SHARC DSP images (`ORG`, `PNO`, `FX`, `SY1SY2`, `SMP`), live ARM↔DSP mailbox & return path (`ns4-nds8`), and `SMP` CNSP page refill (`ns4-pnoc`)
- [ ] Enforce real-time audio invariants: pre-allocate all SRAM/SDRAM/ring buffers at init; zero heap allocations, locks, or disk I/O inside `process_block()`
- [x] Add a CLI render smoke test (`ns4 render-lle` or `nord-tools` binary) that boots a user-supplied OS image and renders stereo audio end-to-end
- [x] Unit tests with synthetic in-memory fixtures verifying lockstep scheduling and zero-allocation audio rendering

## Out of Scope
GUI/plugin UI wiring (`ns4-lle6`, `ns4-lle7`).

## Summary of Changes (2026-11-27, partial)
New crate `crates/nord-lle` (virtual-clock engine over ARM0 and the DSP images (PNO core 1 and 2, ORG core 2, SY, SMP, FX 1, FX 2; ORG core 1 is not loaded), routing, return path via `nord-arm`, SMP refill hook, input and telemetry traits, directory loader), `BusNode::post` / per-node time and input and output levels in `nord-sharc`, binary `lle_engine_run`. Spec [lle-engine](../docs/specs/lle-engine.md), run [lle-engine-run](../docs/research/lle-engine-run.md), D253.

Result on local images: boots, no fault in 4,000 ticks, two runs equal in ARM state, DSP core state and counters (the digest hashes both since the review), 102x and 108x slower than real time with the factory EEPROM and 155x to 283x with the B3 EEPROM, on a busy host (one or two runs each, an order of magnitude), **all outputs silent, audio all zero (cause open)**. Of the 8 DSP cores 7 are loaded, 6 are driven by ARM messages and the ARM addresses 7; SY is loaded but idle (no message addressed to it); ORG core 1 is not loaded (it does not return to the poll loop under the `org` preset) and its 912 messages are counted without a chip; PNO core 2 is loaded. Silence bisect (see the run note): every node input and output stays 0.0 for 0.5 s of virtual time, with the factory-restore EEPROM and with the B3 factory program recalled; a standalone PNO core 1 with the known Vox script is audible (peak 0.117), so the preset, tap and wiring are fine; after the key no key flag or weight word reaches PNO core 1, only housekeeping. Missing data: the ARM-side key-flag and weight sender (open in `pno-full-pass.md`) or an EEPROM state that reaches it. Criteria 1 (engine composed, return path has two of four layers) and 3 (smoke test runs, no audio) are partly met and stay unticked; 2 (no alloc/locks in `process_block()`) is not met (offline engine); 4 (synthetic tests) has scheduling, routing, return, refill, determinism and fault tests, not zero-allocation.

## 2026-12-23
The summary above is stale on two points: the outputs are no longer all silent, and ORG core 1 is loaded (slot `org1`; see `ns4-lle4`). Still open per [lle-engine](../docs/specs/lle-engine.md): the return path has only part of its layers, the SMP page refill is synthetic only, `process_block` is not allocation free and has no zero-allocation test. Open PR #1239 removes the allocations of the SY pitch link only.

2026-12-23 (realtime pass): a warmed-up `LleEngine::step` over a scripted ARM makes no allocator call (`crates/nord-lle/tests/engine_no_alloc.rs`: bus, mailbox pass nodes on the interpreter and uop tier 1, SY and SMP nodes). Criterion 2 stays unticked: no `process_block()`, ARM0 and the opt-in routes are not covered.

## 2026-12-24: SY voices freed by the DSP (opt-in)

- `--sy-voice-free` / `set_sy_voice_free` passes the SY's rising idle bits to the ARM return model; default off (D1456). Unit tests through a `sy` core node; on v1.68 the mask reads all idle and nothing rises without a sample voice. Open: observe a freed voice with a SAMPLE program, and the release bit timing (needs ARM and SY interleaved inside a tick).

## 2026-12-24: live layer of the DSP return (opt-in)

- `--live-return` / `set_live_return` (D1493): words the ARM reads and never wrote come from the cores, one tick late. The one-word read hook now follows the OS version (`--master-clock` did nothing on v1.68). Open: release mask timing, note-on peeks not observed.

2026-12-26 sweep: ticked the synthetic test box: `crates/nord-lle/tests/engine_no_alloc.rs` (`a_warmed_up_step_does_not_allocate`) and `src/engine_tests.rs` (`the_dsp_chain_runs_through_the_bus_with_one_pass_of_latency_per_hop`, `the_same_inputs_give_the_same_bytes_and_other_inputs_do_not`) pass today. It covers `LleEngine::step` with a scripted ARM, not ARM0.
2026-12-26 sweep: left: full unified engine (return path partial, SMP refill tested synthetically only, [lle-engine](../docs/specs/lle-engine.md)) and real-time safe `process_block()` (none exists).

## 2026-12-26: block output (W13)

- `LleEngine::process_block` and `Resampler` (48 kHz and other host rates). Allocation free over the scripted ARM (`tests/engine_no_alloc.rs`).
- Criterion 2 stays unticked: with the real `Arm0` a 5,120 frame run makes about 5,100 allocator calls, the traced ones in `nord-arm` `cpu/predecode::build_page` ([lle-live-backend](../docs/research/lle-live-backend.md)). Fix belongs to W12 (`nord-arm`).

## 2026-12-27: predecode page reuse

- `nord-arm` reuses dropped predecode page buffers (`machine/fastrun/code_cache.rs`); `Arm0` reserves 64 spares after the boot. `tests/arm0_no_alloc.rs` covers `process_block` with the real `Arm0` on synthetic code.
- v1.66, all chips, default tiers: 0 allocator calls over 102,400 frames (about 5,100 per 5,120 before), same digest ([lle-live-backend](../docs/research/lle-live-backend.md) s2).
- Criterion 2 stays unticked. Known to allocate: the superblock ARM tier (about 9,000 calls per 5,120 frames, the plugin's live engine uses it); more than 64 new ARM code pages after the boot; `Arm0::tick` when it formats and prints a fault warning (that is also I/O). Not measured with real images: native ARM tier, uop DSP tier, opt-in routes (firmware routing, SMP refill, return feeds, logs), DSP threads, new guest memory pages, queues growing past their earlier peak, panel events.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Full return path, SMP refill, allocation free process_block in every tier.

## 2026-12-29: SMP page refill on real data

- `crates/nord-lle/tests/smp_refill_fw.rs`: booted ARM, factory Astoria Grand, three held keys; 50,560 words equal the file, 9 of 9 strokes read from their start ([lle-smp-refill-real-data](../docs/research/lle-smp-refill-real-data.md)). One watched file only (`ns4-s2pn`).

## 2026-12-30: state of the criteria

- Criterion 1 ticked: one `LleEngine` runs ARM0, the five images, the return path (SY masks, ARM shadow, live layer) and the SMP refill on the real v1.66 images (`tests/process_block_fw_no_alloc.rs`, `tests/smp_refill_fw.rs`). Left as limits, not as missing parts: the live layer is off in the library (on in `lle_engine_run`), one tick late, one watched `.npno` (`ns4-s2pn`), images read from a directory and not from the OS update file.
- Criterion 2 stays unticked. Done: `process_block` makes no allocator call on the real images, baseline ARM and interpreter DSP, with the routes `lle_engine_run` uses for a piano program; the ARM warning text is off inside blocks. Left: the superblock ARM tiers (8,000 to 11,400 calls per 5,120 frames, the plugin's live engine uses them), more than 64 new ARM code pages, the DMA wire, core aliases and other opt-in routes, DSP threads.

## 2026-12-30: superblock re-layout loop

- A re-laid trace was laid out again every 64 entries, for ever. It now keeps its layout: superblock ARM `process_block` goes from 8,000 to 11,400 allocator calls per 5,120 frames to 94 to 402, same digests ([lle-live-backend](../docs/research/lle-live-backend.md)).
- Criterion 2 stays unticked: a trace built for code that gets hot later still allocates. Zero needs pre-allocated trace storage in `nord-arm`, or the baseline ARM tier inside blocks (in the runs measured it was not slower).

