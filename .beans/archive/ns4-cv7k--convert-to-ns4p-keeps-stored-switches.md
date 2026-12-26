---
# ns4-cv7k
title: 'ns4 convert --to-ns4p keeps zones, sustain, pitch stick and hold'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T10:30:00Z
updated_at: 2026-12-26T10:30:00Z
---

## Context
[forum-resonance-hey-brother-hardware](../../docs/research/forum-resonance-hey-brother-hardware.md) finding 4 and [factory-bug-programs-vs-lle-w14](../../docs/research/factory-bug-programs-vs-lle-w14.md) follow-up: a program rebuilt from JSON lost its stored switches.

## Higher Goal
Lossless `CBIN` round trip (AGENTS.md rule 5).

## Acceptance Criteria
- [x] Zones, SUSTPED, KB Hold, pitch stick and clock keyboard sync survive JSON
- [x] An unedited export with its template is byte-identical

## Out of Scope
Carrying unmodelled bits inside the JSON. Writing the derived scene masks.

## Summary of Changes
`cbin/program_switches.rs`, `ns4 convert --template`. All 384 factory programs: switches kept 0 to 384; byte-identical with `--template` 0 to 384.
