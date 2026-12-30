---
# ns4-wlko
title: 'String Res: voice walk order, release and pedal lift against the LLE'
status: todo
type: task
priority: high
created_at: 2026-12-29T20:00:00Z
updated_at: 2026-12-29T20:00:00Z
---

## Context
`tools/lle_piano_resonance_compare.py` shows the opt-in String Res voices match the LLE for one held key only (`docs/research/piano-resonance-voices.md` s11, D2034). Issue 1977 stays open for the default.

## Higher Goal
String Res is audible by default and follows the firmware.

## Acceptance Criteria
- [ ] Port the voice order of `0xC003DDC0` and the stop rule, so chords and the pedal lift build what the firmware builds.
- [ ] Trace why releasing the struck key ends its resonance signal in the LLE.
- [ ] Trace the signal at a lift after both keys were let go.
- [ ] Every row of the comparison agrees; then make the voices the default with a legacy opt-out.

## Out of Scope
The invented modal resonators.
