---
# ns4-dbmv
title: the_level_stage_sees_the_scaled_signal fails on Windows
status: completed
type: bug
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

**Context**
The test came with #1430 and failed only on `windows-latest` (`-0.0030352143` against `-0.003031513`).

**Higher Goal**
CI says something about the change under test on every platform.

**Acceptance Criteria**
- [x] Root cause found: the two paths built the input in a different order, one ulp apart, and the 16 bit delay line turns that into one stored word
- [x] The test compares bit-identical inputs; the tolerance stays `1e-7`
- [x] No change to the audio code

**Out of Scope**
The delay stage itself.

**Summary of Changes**
Test only, in `fx/fw_delay_bus.rs`: the reference input is built as the chain builds it, over 16 amplitudes.
