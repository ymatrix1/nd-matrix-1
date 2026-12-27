---
# ns4-pps8
title: 'LLE plays the piano through the SMP post stage by default'
status: completed
type: task
priority: normal
created_at: 2026-12-26T23:00:00Z
updated_at: 2026-12-26T23:00:00Z
parent: ns4-tg1t
---

**Context**: The piano reached the LLE only through a unity tap before the SMP post stage, or with `--smp-gates` holding the four gate words open (`ns4-d83b`, `audio-remaining.md` s2).

**Higher Goal**: Piano release, Wah, comp and amp can be compared through the firmware's own signal path.

**Acceptance Criteria**
- [x] `lle_engine_run` sounds a piano with no tap and no gate write; `--smp-gates` removed
- [x] The census plays pianos through that path by default, with an opt-out
- [x] RoomUpright Whl and DistantGrand sound without a stand-in
- [x] Findings recorded with provenance tags (`docs/research/lle-piano-post-stage.md`)

**Out of Scope**: `lle_golden` and library defaults, a rotary bus in the firmware routing, OQ95.

## Summary of Changes

The sample DSP's IIR accelerator runs by default in `lle_engine_run` (`NS4_LLE_IIR_ACCEL=0` opts out). Census `--mixed-piano` and `--piano-post-stage` are replaced by the opt-out `--piano-bus-tap`. To Rotary programs stay on the layer bus tap. The 384 program census was rerun ([lle-piano-post-stage](../docs/research/lle-piano-post-stage.md) s4).
