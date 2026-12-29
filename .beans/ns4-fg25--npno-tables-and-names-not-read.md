---
# ns4-fg25
title: '`.npno`: several header tables, stroke fields, the long name and variant label are not read'
status: todo
type: task
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): tables at 0x338, 0x448..0x5CC and 0x679 (up to 294 programs), stroke record +0x2C..0x3A; name 0x68 and label 0x88 never shown.

## Higher Goal
Every stored field has a known meaning; the app shows the full sound name.

## Acceptance Criteria
- [ ] Tables traced to firmware readers
- [ ] Name and variant label parsed and shown

## Out of Scope
Loop region (ns4-zf7l).

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: partial. long_name not shown, variant label at 0x88 not parsed, tables not traced.
