---
# ns4-3n0d
title: 'Phase 6b B2: control inventory data from manual ch. 3-9'
status: in-progress
type: task
created_at: 2026-11-12T21:36:07Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-xc5n
blocked_by:
    - ns4-7ky2
---

## Context
The gap list in control-inventory.md is from a code review, not the manual; counts are unverified.

Plan: `docs/ROADMAP.md` Phase 6b, `docs/specs/control-inventory.md`, decision D15 in `docs/DECISIONS.md`, OQ8..OQ14 in `docs/OPEN-QUESTIONS.md`.

## Higher Goal
Every Nord Stage 4 front-panel control from the manual exists in the emulator with a layout rect, a renderer and a binding (Bound, UiOnly or Unsupported), drawn as a 2.5D panel shared by the standalone app and the plugin editor.

## Acceptance Criteria
- [x] Every control in manual chapters 3-9 has a ControlId, kind, manual page and provenance tag
- [ ] Per-section and per-kind counts match the manual and the reference panel photo (manual done; photo checked for headline counts only, per-knob check needs a higher-resolution photo or B8 layout)
- [x] Counts in control-inventory.md marked verified with the check used (pinned tests in `crates/nord-panel/src/inventory/tests.rs`; manual-only, see photo note above)

## Out of Scope
- Redistributing Clavia photos, manuals or firmware; `.reference/` stays git-ignored
- Renaming or removing host parameter IDs shipped by the DAW plugin (stable contract)

## Summary of Changes

2026-12-27 (render count): physical controls counted on the public HA88 top-down render and pinned (`inventory/photo_counts.rs`, [control-inventory](../docs/specs/control-inventory.md) 5.1). Counts match apart from listed shared controls. The second criterion stays open: the Synth `FILTER ON` button has no inventory entry, `synth.voice.priority` is a Shift function on the render, and LED positions were not compared one by one.

- New crate `crates/nord-panel` (types + `inventory/`, 12 files, all under 400 lines) with 273 `ControlEntry` records: 66 `Bound`, 49 `UiOnly`, 158 `Unsupported` (each tied to an existing bean).
- Tests check unique ids, pages 11-53, `Bound` ids against `nord-plugin` sources, bean existence, and pinned counts.
- `docs/specs/control-inventory.md` §2/§4/§5 and the gap list rewritten; `visual-style-and-panel.md` §4.6 gains the green split LEDs and unknown fader LED count.
- Not done: per-knob photo comparison, layout rects (`rect_mm`), renderers.

2026-12-24: B8 is scrapped ([D1207](../docs/decisions/D1207-scrap-the-classic-25d-panel-tasks.md)), so the per-knob check can no longer wait for a B8 layout. The counts in the Summary are historical: `docs/specs/control-inventory.md` now lists 274 controls, `Bound` 208, `UiOnly` 66, `Unsupported` 0.

2026-12-26 sweep: left: a recorded per-section and per-kind count check against the panel photo. The layout places most ids from photo crops ([control-inventory](../docs/specs/control-inventory.md) s7, 13 ids still `ESTIMATED`), but s5 still says only the headline counts were checked.

## Triage 2026-12-29

State at main `48c07c6b`: partial. FILTER ON inventory entry and LED comparison.
