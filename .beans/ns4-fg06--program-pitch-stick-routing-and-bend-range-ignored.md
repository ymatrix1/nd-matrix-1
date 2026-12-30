---
# ns4-fg06
title: 'Program pitch stick switches and Synth bend range are ignored by default'
status: todo
type: bug
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): 21 programs differ on a synth layer (stick off or range not 2), 14 on a piano layer. `program_performance` applies them.

## Higher Goal
Moving the pitch stick bends the layers the program says, by its range.

## Acceptance Criteria
- [ ] Stick routing and range applied on load by default
- [ ] Opt-out flag

## Out of Scope
KB Hold (ns4-khld).

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1966. Program pitch stick on by default with opt-out.
