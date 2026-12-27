---
# ns4-lgen
title: 'Plugin: a project without moved names puts host default envelope times over the program'
status: completed
type: bug
priority: high
created_at: 2026-12-27T15:00:00Z
updated_at: 2026-12-27T15:00:00Z
---

## Context
Follow-up of D1875. A project saved before the edited parameter names (TD-21) restores whole groups, so `synth_attack` / `synth_decay` / `synth_release` at their host defaults (10 ms, 800 ms, 300 ms) are written over the loaded program. Before D1875 those writes were not heard.

## Higher Goal
Such a project sounds as when it was saved.

## Acceptance Criteria
- [x] Reproduced by a test, then fixed (`env_rearm_tests`)
- [x] An envelope parameter off its default still wins
- [x] Decision records the limit

## Out of Scope
Projects that name their edited parameters. Cutoff, resonance and drive, which were heard when saved.

## Summary of Changes
`program_hold/restore.rs`.
