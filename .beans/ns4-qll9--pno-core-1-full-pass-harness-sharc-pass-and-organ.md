---
# ns4-qll9
title: PNO core 1 full pass harness (sharc-pass) and organ end to end
status: in-progress
type: task
created_at: 2026-11-13T14:36:30Z
updated_at: 2026-12-26T03:00:00Z
---

Context: the oracle ran single PNO routines only. Higher Goal: run real organ programs end to end through the P4I pass. Acceptance Criteria: - [x] sharc-pass runs the complete pass with ARM scripts - [x] Pipe and Vox chord audio - [x] writer of the 0x1229B3 weights located - [ ] key flag writer. Out of Scope: nord-core, sharc core. Summary of Changes: see PR.

2026-12-26 sweep: left: the ARM key flag writer (and taper writer) is still not located, [OQ17](../docs/OPEN-QUESTIONS.md). The other three boxes hold ([pno-full-pass](../docs/research/pno-full-pass.md)).
