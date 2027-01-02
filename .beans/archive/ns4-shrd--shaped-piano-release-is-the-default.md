---
# ns4-shrd
title: 'Shaped piano release is the default, with a legacy opt-out'
status: completed
type: task
priority: normal
created_at: 2027-01-01T15:45:00Z
updated_at: 2027-01-01T16:40:00Z
---

## Context

The shaped release failed D2026 condition 5 (docs/research/piano-release-slew-lle.md). The owner approved it as the default.

## Higher Goal

The default follows the firmware.

## Acceptance Criteria

- [x] `piano_shaped_release` on by default with `--legacy-piano-shaped-release`; the Clavinet keeps its own switch
- [x] Decision file with the approval, `render_hash`, 384 program sweep, D22 numbers or "not run"

## Out of Scope

`piano_release_time` and `piano_slew`.

## Summary of Changes

Default flipped (D2162). 55 programs change; the opt-out renders 384 of 384 as before.
