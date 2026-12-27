---
# ns4-lla7
title: 'SY1SY2 sample feed'
status: completed
type: task
priority: normal
created_at: 2026-11-28T19:41:19Z
updated_at: 2026-12-27T16:00:00Z
parent: ns4-lle1
---

## Context
Audit rows A07 of [`docs/research/lle-assumptions-audit.md`](../../docs/research/lle-assumptions-audit.md).

SY1SY2 runs on a placeholder: one FIFO reset per batch of ARM messages, staging buffers refilled with a header word the unpacker accepts so the ring carries control flow and no sample data (`crates/nord-sharc/src/runner/live_sy.rs:12,13,47`, D111), two audio ISRs per bus tick (`runner/audio_bus_sy.rs:8`), external-port DMA complete at once with no bus timing (`core/periph/epchain.rs:19,169`). In the engine run SY is loaded and idle (no message for comm 3), so the synth and sample layers that use it produce nothing real.

## Higher Goal
No `ASSUMED` tag is left on a constant the LLE output depends on where firmware, a public datasheet, a local recording or a hardware measurement can settle it, so the LLE output matches the real keyboard (epic `ns4-lle1`, audit [`docs/research/lle-assumptions-audit.md`](../../docs/research/lle-assumptions-audit.md)).

## Acceptance Criteria
- [x] The external-port chain of the SY image (204 TCBs, VERIFIED) is modelled against the user's sample bank, as `smp_refill` does for `.npno`; no placeholder `STAGING_FILL` remains in the LLE path
- [x] SY frame words for a sample program equal the HLE sample engine within the verified resampler bound (test on a synthetic fixture, command on real data)
- [x] The ISR rate per tick is retagged EMPIRICAL with D211 as the source
- [x] An EMPIRICAL comparison with a hardware recording of a sample program is made, or listed in `docs/OPEN-QUESTIONS.md`
- [x] `live_sy.rs`, `audio_bus_sy.rs`, `epchain.rs` tags follow the result
- [x] Every tag touched is changed in the doc comment next to the item and mirrored in its spec in the same PR (`.agents/rules/provenance-in-code.md`); what stays unresolved moves to `docs/OPEN-QUESTIONS.md`
- [x] The row is removed from the audit note, or its target tag is recorded there

## Out of Scope
The SMP piano path (done in `ns4-pnoc`). Shipping sample data.

2026-12-25 audit: partial: chain stream modelled; `STAGING_FILL` still the default.

2026-12-26 sweep: left: every box. `STAGING_FILL` is still written in `crates/nord-sharc/src/runner/live_sy.rs` (`refill`), the per-tick ISR rate is still tagged ASSUMED in `runner/audio_bus_sy.rs`, and audit row A07 is still in [lle-assumptions-audit](../../docs/research/lle-assumptions-audit.md).

2026-12-26: `SMP_ISRS_PER_PASS` retagged EMPIRICAL (D211); the SY rate is VERIFIED in `sy_rate.rs` since D1213. The other criteria (external port chain model, `STAGING_FILL`) were not worked on.

2026-12-26: criterion 4 met by the second branch: no comparison is made, so it is listed as OQ104 in `docs/OPEN-QUESTIONS.md`. The other open boxes are unchanged.

2026-12-26: `lle_engine_run --sample FILE --sy-chain` (opt-in) reads the file through the SY's own external-port chain with no PCM feed and no `STAGING_FILL`, and matches the decoded stroke feed within 1e-6 until the stroke ends ([sy-chain-sample-file](../../docs/research/sy-chain-sample-file.md)). Left: the chain as the default, several sample files from the library, and the comparison with the native sample engine.

2026-12-27: the chain is the default in `lle_engine_run` and the golden harness, with each program's own files from the user's library; `STAGING_FILL` is removed; the bank 2 latch is modelled. Left: criterion 2 (frame words against the HLE sample engine).

## Summary of Changes
`sy_flash`, `sample_resolve`, one directory slot per flash block (`sample_bind`), the latch in `epchain.rs`, `--sy-pcm-feed` as the opt-out ([sy-chain-sample-file](../../docs/research/sy-chain-sample-file.md)).

2026-12-27: criterion 2 met. The frame words equal the native decoder, tail filter, kernel rule and step to float rounding, on a synthetic stroke in CI and with `sy_frame_compare` on factory samples; a loop wrap is not covered ([sy-frames-native](../../docs/research/sy-frames-native.md), D1885).
