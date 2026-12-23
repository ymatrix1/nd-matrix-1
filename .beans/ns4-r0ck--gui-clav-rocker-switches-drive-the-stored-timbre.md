---
# ns4-r0ck
title: 'GUI: Clav rocker switches drive the stored Timbre value'
status: todo
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
`piano_logic.rs::timbre_cycle` steps `piano_ui.clav_timbre` on the Clav type but never sends it to the engine (`PianoLayer::timbre_rocker`). The value order is known: `kEq` bit 0 Soft, bit 1 Treble, bit 2 Brilliant ([piano-timbre-gain](../docs/research/piano-timbre-gain.md) s9, `CLAV_SOFT`, `CLAV_TREBLE`, `CLAV_BRILLIANT`).

## Higher Goal
The panel controls the Clav Timbre as the instrument does.

## Acceptance Criteria
- [ ] TIMBRE on a Clav sets the layer's rocker value, and loading a program shows it on the panel
- [ ] Tests for both directions; default render unchanged

## Out of Scope
The filters themselves (ported, opt-in), the OLED pop-up text of the firmware, section 0 of the filter request (OQ74).
