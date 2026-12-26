---
# ns4-r0ck
title: 'GUI: Clav rocker switches drive the stored Timbre value'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-25T00:00:00Z
---

## Context
`piano_logic.rs::timbre_cycle` steps `piano_ui.clav_timbre` on the Clav type but never sends it to the engine (`PianoLayer::timbre_rocker`). The value order is known: `kEq` bit 0 Soft, bit 1 Treble, bit 2 Brilliant ([piano-timbre-gain](../../docs/research/piano-timbre-gain.md) s9, `CLAV_SOFT`, `CLAV_TREBLE`, `CLAV_BRILLIANT`).

## Higher Goal
The panel controls the Clav Timbre as the instrument does.

## Acceptance Criteria
- [x] TIMBRE on a Clav sets the layer's rocker value, and loading a program shows it on the panel
- [x] Tests for both directions; default render unchanged

## Out of Scope
The filters themselves (ported, opt-in), the OLED pop-up text of the firmware, section 0 of the filter request (OQ74).

2026-12-24: `timbre_cycle` (`crates/nord-gui/src/panel/piano_logic.rs:294`) is now called only by `piano_logic_tests.rs`: the classic panel is gone ([D1207](../../docs/decisions/D1207-scrap-the-classic-25d-panel-tasks.md)) and `modern_ui/bays/piano.rs` has `TIMBRE VOICING` chips but no Clav rocker control. The criteria apply to the Modern UI.

## Summary of Changes
`CLAV EQ` chips in the Modern UI piano bay (`PianoEdit::LayerRocker`, `PianoLayer::set_timbre_rocker`); `PianoView` carries the rocker value of a loaded program. Dimmed in the plugin (D1573). Without the opt-in firmware filter the combinations play the nearest TIMBRE contour.
