---
# ns4-pgan
title: 'Pedal menu GAIN: check the scale against the firmware'
status: todo
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-27T04:00:00Z
---

**Context**: the engine multiplies a pedal by 1 to 10 (`ASSUMED`). The firmware multiplies the raw sample by `gain + 64` ([panel-analog-inputs](../docs/research/panel-analog-inputs.md) s4.1).

**Higher Goal**: the menu GAIN acts as on the instrument.

**Acceptance Criteria**
- [ ] Find the writer of the pedal object's gain field and its values for the menu range 1 to 10
- [ ] Port the scale if it differs

**Out of Scope**: the pedal Type settings (wiring only).
