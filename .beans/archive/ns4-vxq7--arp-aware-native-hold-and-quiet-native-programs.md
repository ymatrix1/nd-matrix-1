---
# ns4-vxq7
title: Arp-aware native hold and quiet native programs
status: completed
type: task
created_at: 2026-12-07T19:34:34Z
updated_at: 2026-12-26T09:00:00Z
---

**Context**
Chain tap census rerun (PR 871, docs/research/chain-tap-census.md, audio-remaining row 24).

**Higher Goal**
Close the census gap causes.

**Acceptance Criteria**
- [x] 5th Poly Arp silent natively; 18 programs peak below -35 dBFS. Brief: docs/research/chain-tap-census-followups.md
- [x] Cause per program, opt-in fix or research note, census rerun

**Out of Scope**
Default flips without the owner's OK.

**Summary of Changes**
Research note and probes; no engine change.

2026-12-26 sweep: left: both boxes, no fix or per-program cause found; [chain-tap-census](../docs/research/chain-tap-census.md) s3 (causes 6 and 7, rerun 2026-12-23) still lists the silent 5th Poly Arp and the quiet programs.

2026-12-26 (W15): 5th Poly Arp is the hold length; 15 programs under -35 dBFS at 0.25 s, 5 at 4 s; the programs far under the LLE are held down by the filter path ([w15-synth-probes](../docs/research/w15-synth-probes.md) s5). Follow-up `ns4-q7fe`.
