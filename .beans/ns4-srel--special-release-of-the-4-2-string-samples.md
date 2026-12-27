---
# ns4-srel
title: 'Sample voice: the special string release of the 4.2 samples'
status: todo
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-27T04:00:00Z
parent: ns4-trkb
---

**Context**: 7 factory samples set `\0sty` byte 95. The ARM turns bytes 96..104 into three per-key curves ([sample-style-chunk](../docs/research/sample-style-chunk.md)). OS v1.30 added the feature.

**Higher Goal**: string samples release as on the instrument.

**Acceptance Criteria**
- [ ] Trace the PNO core 2 readers of the voice words `-24` and `-21`
- [ ] Trace how the per-key release offset of bytes 79..81 applies to the release knob
- [ ] Port both, checked against the running DSP

**Out of Scope**: the sample voice EQ (`ns4-sq7e`).
