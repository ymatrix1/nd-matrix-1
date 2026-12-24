---
# ns4-w7kd
title: Flip every firmware-verified switch to default (third LLE batch)
status: completed
type: task
created_at: 2026-12-22T13:30:00Z
updated_at: 2026-12-22T13:30:00Z
---

## Context
Owner instruction (2026-12-22, relayed by the coordinating session): "feel free to flip everything that is validated through firmware and lle". A lower guard score is no longer a reason to keep a validated switch opt-in.

## Higher Goal
The default render follows the firmware wherever the behaviour is verified.

## Acceptance Criteria
- [x] Every switch audited; unverified or unmeasured parts listed with the reason
- [x] Each flip has an opt-out, also covered by --legacy-all
- [x] Unit tests that fail without the change
- [x] Guard numbers reported, including new clipping
- [x] Specs, ROADMAP and a decision record updated

## Out of Scope
Merging; switches with an ASSUMED or unmeasured part that shapes the sound; CHOR 40-bit (CPU cost).

## Summary of Changes
- Fifteen switches on by default, listed in D1314a with their opt-outs (program Transpose and the volume law landed by D1169 first).
