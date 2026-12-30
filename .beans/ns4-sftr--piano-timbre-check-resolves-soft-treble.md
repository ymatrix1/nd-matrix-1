---
# ns4-sftr
title: 'When the piano timbre is checked, resolve Soft+Treble of OS v1.68 too (OQ44)'
status: todo
type: task
priority: normal
created_at: 2026-12-29T20:00:00Z
updated_at: 2026-12-29T20:00:00Z
---

## Context
Owner note: "if the piano timbre is checked (--firmware-piano-timbre, D209), resolve Soft+Treble of OS v1.68 (OQ44) together." The open question is the OQ44 row of [OPEN-QUESTIONS](../docs/OPEN-QUESTIONS.md) (menu choice `Soft+Treble`, [os-1-68-vs-1-66](../docs/research/os-1-68-vs-1-66.md)); D217 uses the same number for another, closed question. Related: `ns4-fg02`.

## Higher Goal
One pass over the piano timbre settles both.

## Acceptance Criteria
- [ ] The check of `--firmware-piano-timbre` also answers what v1.68 does with `Soft+Treble` (stored value range and order of `Edt_Pno_kEq`)

## Out of Scope
Any work before the timbre is checked.

## Summary of Changes
None yet.
