---
# ns4-epfv
title: 'Piano Electric timbre family: what is [sound+0x64B8]?'
status: completed
type: task
created_at: 2026-12-24T15:30:00Z
updated_at: 2026-12-24T15:30:00Z
parent: ns4-trkb
---

## Context
The timbre port assumed the five-mode Electric family without knowing the field that chooses it.

## Higher Goal
Dyno1 / Dyno2 on factory programs rest on evidence.

## Acceptance Criteria
- [x] Field identified (ARM run and disassembly) and checked against every factory Electric file

## Out of Scope
The three-mode family of files of major version 5 or older.

## Summary of Changes
The field is the `.npno` major version; factory files are 6.x, so the port is right for them. No behaviour change.
