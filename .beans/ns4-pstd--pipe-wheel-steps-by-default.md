---
# ns4-pstd
title: 'Pipe wheel steps from the ARM words by default'
status: completed
type: task
priority: normal
created_at: 2026-12-27T14:00:00Z
updated_at: 2026-12-27T14:00:00Z
---

**Context**: `--pipe-steps` reads the firmware's increment and Fine Tune words and was left opt-in (D1463).

**Higher Goal**: Switches validated against the firmware are the default, with an opt-out.

**Acceptance Criteria**
- [x] On by default when `NS4_WAVE_TABLES` names a readable OS update file
- [x] `--pipe-steps off`, `--legacy-pipe-steps` and `--legacy-all` keep the ladder
- [x] Plugin and standalone preload the tables; presets keep them

**Out of Scope**: an LLE or hardware audio comparison.

## Summary of Changes

Default in `from_args`, preload and presets; `pipe_steps_status_of`; opt-out; spec.
