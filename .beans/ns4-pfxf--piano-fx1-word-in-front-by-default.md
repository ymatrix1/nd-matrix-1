---
# ns4-pfxf
title: 'Piano FX1 word in front of the insert effects by default'
status: completed
type: task
priority: normal
created_at: 2026-12-27T19:00:00Z
updated_at: 2026-12-27T19:00:00Z
---

**Context**: `--piano-fx1-front` (D1621) was opt-in; making it the default needed the owner.

**Higher Goal**: Insert effects hear the piano at the level the comparisons support.

**Acceptance Criteria**
- [x] On in a new engine and in `FirmwareOptions`
- [x] `--legacy-piano-fx1-front` and `--legacy-all` restore the placement behind the rack
- [x] Spec and decision updated

**Out of Scope**: the envelope wah gap of D1621 (still open).

## Summary of Changes

Default, opt-out, test, piano-engine spec.
