---
# ns4-v7ch
title: 'Synth layers start on the firmware voice channels (unison width, stacked saws)'
status: completed
type: task
priority: normal
created_at: 2026-12-27T07:00:00Z
updated_at: 2026-12-27T09:30:00Z
parent: ns4-tg1t
---

**Context**: [audio-remaining](../docs/research/audio-remaining.md) row SUPER: programs over 10 dB in width, with the layer start phases of stacked saws untraced.

**Higher Goal**: stacked layers start as the firmware starts them.

**Acceptance Criteria**
- [x] Voice assignment over layers traced in the ARM and the LLE.
- [x] Ported behind a switch; default renders unchanged.
- [x] Measured against the LLE over the layered factory programs.

**Out of Scope**: default flips; `--synth-layer-pan`; Mono, Legato and arpeggiator voices.

## Summary of Changes

`--synth-voice-channels` (opt-in, [D1871](../docs/decisions/D1871-synth-voice-channels-opt-in.md)). Method, numbers and limits: [synth-voice-channels](../docs/research/synth-voice-channels.md).
