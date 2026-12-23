---
# ns4-s7ch
title: sharc_plus_chips test outdated by the SECI status push
status: completed
type: bug
priority: normal
created_at: 2026-12-23T06:45:00Z
updated_at: 2026-12-23T06:45:00Z
---

**Context** `crates/nord-lle/tests/sharc_plus_chips.rs` failed on main with the v1.66 images (CI has none, so it skips there). Since `aa1191238` a SHARC+ `SECI` entry pushes the status stack (D1232), and its `RTI` costs one more cycle.
**Higher Goal** The firmware-gated tests hold the current chip model.
**Acceptance Criteria**
- [x] Failure reproduced; with vector 15 removed from the push list all five images are identical with and without the flag
- [x] Test asserts the exact difference: one cycle a pass on PNO core 1 and FX core 1, and only the FX core 1 `EMUCLK` words in data memory
- [x] `fw_velocity.rs` comment matches `docs/research/synth-velocity.md`
**Out of Scope** Measuring the status pop cost of a `SECI` return on a SHARC+ (the model's one cycle was measured on the 214xx `TMZHI`).

## Summary of Changes
Test rewritten and renamed, `docs/research/sharc-interrupt-vectors.md` updated, comment in `fw_velocity.rs` aligned. No model code changed.
