---
# ns4-omch
title: 'Plugin OmniSplit Choke ignores Transpose'
status: todo
type: bug
priority: high
created_at: 2026-12-30T15:30:00Z
updated_at: 2026-12-30T15:30:00Z
---

## Context
`crates/nord-plugin/src/midi.rs` calls `damp_top_key(note)` with the untransposed note, so at Transpose +2 a choked top note (94) keeps ringing. From the #1998 review; ns4-i198 does not mention it.

Found by a review of the cloud sessions before archiving them, at main `ed0aecf6f`.

## Higher Goal
Choke works at any transposition.

## Acceptance Criteria
- [ ] A test reproduces the ringing note
- [ ] The choke uses the transposed note
- [ ] Sibling paths that use the raw note are checked

## Out of Scope
Anything not named above.

## Summary of Changes
None yet.
