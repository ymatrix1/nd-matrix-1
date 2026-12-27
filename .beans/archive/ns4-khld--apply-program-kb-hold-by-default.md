---
# ns4-khld
title: Apply program KB Hold by default
status: completed
type: bug
priority: normal
created_at: 2026-12-26T10:00:00Z
updated_at: 2026-12-26T16:00:00Z
---

## Context
The ARM holds the notes of a program that stores KB Hold on (`C/Crackle n Pd Whl` layer A sends no note-off). Native releases them unless `--program-performance` is set ([causes](../../docs/research/arm-native-event-diff-causes.md), [program-performance](../../docs/research/program-performance.md)).

## Higher Goal
A loaded program sounds and releases as on the hardware.

## Acceptance Criteria
- [x] Program KB Hold applied by default; pitch stick switches stay opt-in
- [x] Opt-out flag, decision file, before / after event diff (1 layer to 0)
- [x] The hold can be released from the app and the plugin

## Out of Scope
Pitch stick behaviour. Waits for the open PRs that change `render_opts.rs`.

## Summary of Changes
Applied by default ([D1678](../../docs/decisions/D1678-program-kb-hold-by-default.md)), `--legacy-program-kb-hold` opts out. Event diff: 1 layer to 0.
