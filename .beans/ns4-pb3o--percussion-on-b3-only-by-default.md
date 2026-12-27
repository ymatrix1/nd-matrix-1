---
# ns4-pb3o
title: 'Percussion on B3 only by default'
status: completed
type: task
priority: normal
created_at: 2026-12-27T14:00:00Z
updated_at: 2026-12-27T14:00:00Z
---

**Context**: `--percussion-b3-only` was verified against the firmware and left opt-in for a flips session (D1503).

**Higher Goal**: Switches validated against the firmware are the default, with an opt-out.

**Acceptance Criteria**
- [x] On in a new engine and in `FirmwareOptions`
- [x] `--percussion-b3-only off` and `--legacy-all` restore the old behaviour
- [x] Spec, manual matrix and decision updated

**Out of Scope**: B3 processor percussion; hardware clips.

## Summary of Changes

`OrganLayer` and `FirmwareOptions` defaults, test, organ-engine spec, manual matrix row M20-07.
