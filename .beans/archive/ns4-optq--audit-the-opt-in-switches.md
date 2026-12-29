---
# ns4-optq
title: 'Audit the opt-in switches for default flips'
status: completed
type: task
priority: normal
created_at: 2026-12-27T15:00:00Z
updated_at: 2026-12-27T15:00:00Z
---

**Context**: Many firmware paths are still opt-in. The owner approved flipping what is validated against the firmware.

**Higher Goal**: Know for each switch what validates it, what it costs and what blocks the default.

**Acceptance Criteria**
- [x] Every opt-in switch listed with its check, CPU cost, guard numbers and blocker
- [x] One draft pull request per switch that meets the rule

**Out of Scope**: CPU work on the B3, Leslie, chorus, Bass and Farfisa paths; running the clip guard.

## Summary of Changes

Research note `docs/research/opt-in-default-audit.md`.
