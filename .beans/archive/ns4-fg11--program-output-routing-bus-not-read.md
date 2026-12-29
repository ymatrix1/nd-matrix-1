---
# ns4-fg11
title: 'Program audio routing bus per layer is not read'
status: completed
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): 126 factory programs differ from the commonest value; what each value means is unchecked.

## Higher Goal
Know whether programs route layers to other outputs.

## Acceptance Criteria
- [x] Field offsets and values verified
- [x] Applied to output routing, or recorded as having no effect

## Out of Scope
Second stereo output port (ns4-ux21).

## Summary of Changes
Offsets verified by firmware recall (`tools/arm_program_fields.py`, [program-recall-fields](../../docs/research/program-recall-fields.md)). The buses load into `OutputRouting::bus` (heard in Per Program mode only), show in the Output menu, and STORE writes a changed one.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1967. Per Program bus fields verified and applied.
