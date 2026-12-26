---
# ns4-pf2c
title: 'Synth: keep the last cutoff word ratio instead of recomputing it per voice and sample'
status: completed
type: task
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context
`cutoff_word_ratio` (D490, default on) runs for every synth voice every sample: two `ln`, two `exp2`, one `atan`, while the cutoff rarely changes.

## Higher Goal
Real-time headroom: the `ns4 bench` worst case is above the 128 frame deadline on the 4-core Linux host.

## Acceptance Criteria
- [x] One atomic slot per stored knob; no allocation, lock or thread local on the audio path
- [x] Test: kept and computed ratios are equal bit for bit, also with threads sharing a slot
- [x] `ns4 bench`: worst 3.05 to 2.52 ms, typical 0.97 to 0.87 ms per block, hashes unchanged
- [x] `render_hash` and `program_sweep` (72 factory programs) unchanged

## Out of Scope
The call sites in `synth/render.rs` (open PRs) and the other per-sample voice work.

## Summary of Changes
`synth/fw_knob_words.rs`: `cutoff_word_ratio` returns the kept ratio when `hz` and the stored knob match.
