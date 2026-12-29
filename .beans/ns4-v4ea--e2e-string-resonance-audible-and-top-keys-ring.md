---
# ns4-v4ea
title: 'E2E: String Res changes the sound and undamped top keys ring'
status: todo
type: task
priority: high
created_at: 2026-12-29T04:00:00Z
updated_at: 2026-12-29T04:00:00Z
---

## Context
Issue #1977 passed CI: the String Res switch is practically inaudible by default and the undamped top keys were damped. Tests on `main` check the gate that selects String Res, and `string_resonance_changes_rendered_audio` (`nord-plugin/src/piano_extra_params.rs`) checks that on and off render differently. Neither sets an audible floor for the difference. PR #1998 (draft) fixes the top keys; its notes say String Res stays 50 to 91 dB under.

## Higher Goal
A panel switch that does nothing audible fails a test.

## Acceptance Criteria
- [ ] Engine render, String Res on against off, with a synthetic piano library: the difference is above a stated floor (tag the floor per provenance rules).
- [ ] A key above the last damper keeps ringing after release; a key below does not.
- [ ] Runs in CI without firmware data.
- [ ] The inaudible default is either fixed first or recorded as a known gap with a decision.

## Out of Scope
The sound fix (PR #1998 and its beans).

## Summary of Changes
