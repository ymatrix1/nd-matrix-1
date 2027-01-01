---
# ns4-stlr
title: 'Settled envelope rate tables back to opt-in'
status: completed
type: task
priority: normal
created_at: 2026-12-27T19:00:00Z
updated_at: 2026-12-27T19:00:00Z
---

**Context**: The settled tables became the default with D1314a. D1949 proposes turning them off; the owner has not approved the change yet.

**Higher Goal**: The default follows what matches the recordings best.

**Acceptance Criteria**
- [x] Off in a new engine and in `FirmwareOptions`
- [x] `--synth-settled-rates` and `--firmware-all` turn it on
- [x] Spec and decision updated

**Out of Scope**: why the clip and the full-machine reading disagree.

## Summary of Changes

Default, flag handling, tests, synth-engine spec.
