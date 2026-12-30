---
# ns4-mlga
title: 'Mono and Legato envelope behaviour and arp gate hardness'
status: todo
type: task
priority: normal
created_at: 2026-12-30T15:30:00Z
updated_at: 2026-12-30T15:30:00Z
---

## Context
Mono envelope restart from the current level is ported and on by default (`crates/nord-core/src/synth/mono_restart.rs`, archived ns4-fg19). Left: sample layers and arpeggiator steps (ASSUMED) and Legato velocity, which is not ported. The note on row M34-20 looks stale. Arp gate hardness has no firmware word. Only rows M34-20, M34-21 and M35-16 of `docs/manual-features.tsv`. Archived beans ns4-fg19 and ns4-cog8 may cover part: check first. KB Sync with Master Clock is OQ39.

Found by a review of the cloud sessions before archiving them, at main `ed0aecf6f`.

## Higher Goal
Manual behaviour is ported or explained.

## Acceptance Criteria
- [ ] Coverage by ns4-fg19 and ns4-cog8 checked
- [ ] Ported with tests, or a recorded reason

## Out of Scope
Anything not named above.

## Summary of Changes
None yet.
