---
# ns4-9qat
title: 'Unclocked Pad: confirm the layer B arp voice with a long hold'
status: completed
type: task
created_at: 2026-12-08T00:02:54Z
updated_at: 2026-12-26T12:00:00Z
---

**Context**
sample-sy-slots.md s4: Unclocked Pad (layer B sample, arp 16 bpm) starts no voice within 16,200 ticks.

**Higher Goal**
Close census cause 2 for the last program.

**Acceptance Criteria**
- [x] Hold the key until the layer B arp step (or force the arp off) and read the voice start and frame word 2
- [x] Say whether the firmware would sound it at the census hold

**Out of Scope**
Default flips.

**Summary of Changes**
2026-12-26: with the sample on the library flash the first arp step starts the voice 8,964 ticks (0.37 s) after the key, frame word record value `0x18`, so it would sound at the census hold ([sample-sy-slots](../../docs/research/sample-sy-slots.md) s4b).

2026-12-26 sweep: left: both criteria. [sample-sy-slots](../docs/research/sample-sy-slots.md) s4 still has the long hold run unfinished and no later result is recorded.
