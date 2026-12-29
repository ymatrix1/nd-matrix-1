---
# ns4-fg24
title: '`.nsmp4` stroke record, `meta` chunk and extension fields are not decoded'
status: todo
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): `stk` +0x09..0x11, +0x2D, +0x3E (51 sounds off default), the `meta` chunk and the 4.2 `sty` extension.

## Higher Goal
Every stored field has a known meaning.

## Acceptance Criteria
- [ ] Each field traced to a firmware reader, or recorded as unused

## Out of Scope
Sty EQ and velocity fields.

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: not started. stk fields, meta chunk and sty 4.2 extension not traced.
