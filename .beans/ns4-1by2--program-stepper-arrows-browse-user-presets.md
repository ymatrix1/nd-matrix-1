---
# ns4-1by2
title: Program stepper arrows browse user presets
status: in-progress
type: task
created_at: 2026-12-28T15:47:01Z
updated_at: 2026-12-28T15:47:01Z
---

Context: the Previous/Next arrows step through the Program bay. They skipped user presets saved from the Modern UI.

Higher Goal: arrows reach every saved program, user presets first, then the archive.

Acceptance Criteria:
- [x] Arrows cycle user presets, then the archive, wrapping both ways
- [x] A preset whose file cannot be read is skipped, not a stall
- [x] A test covers the stored .ns4p branch (success) of the stepper
- [x] Before and after screenshots of the stepper behaviour in the PR body

Out of Scope: layout of the bar; the Browser order.

Summary of Changes: shell/program.rs step_program moves on past unreadable presets (load_step_item).
