---
# ns4-fg12
title: 'Program preset references (position, name hash, layer count) are not read'
status: completed
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-28T18:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): most factory programs store non-zero preset hashes (SynA 175). Display only.

## Higher Goal
The app can name the preset a program section came from.

## Acceptance Criteria
- [x] Fields verified and decoded

## Out of Scope
Preset file loading.

## Summary of Changes
`cbin/preset_refs.rs` reads (and writes back from JSON) position, name hash and layer count per section into `GlobalProgramDecoded::preset_refs`. Checked against the factory backup with `tools/ns4_preset_refs.py` ([program-preset-refs](../../docs/research/program-preset-refs.md)). No screen shows the name yet.
