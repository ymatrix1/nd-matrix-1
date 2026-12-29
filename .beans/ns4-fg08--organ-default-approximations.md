---
# ns4-fg08
title: 'Organ defaults: key click, rotary, scanner, B3 Bass, Farfisa and Pipe2 are stand-ins'
status: todo
type: task
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): key click 44 programs, rotary 24, vibrato/chorus 19, B3 Bass 4, Pipe2 4, Farfisa 2.

## Higher Goal
A default organ program runs the firmware's paths.

## Acceptance Criteria
- [ ] Each row has a firmware comparison
- [ ] Ported switches default on, or the reason recorded

## Out of Scope
Firmware Leslie block time (ns4-lspf).

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1979. Key click only; the other rows already record keep or default reasons.
