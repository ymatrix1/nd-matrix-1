---
# ns4-fg23
title: '`.nsmp4` author is always empty: the parser reads two bytes early'
status: todo
type: bug
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-27T04:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): `cbin/sample.rs` reads offset 74 of the `hdr` chunk, the text starts at 76. 191 of 195 factory files have one.

## Higher Goal
The library shows the sound's author.

## Acceptance Criteria
- [ ] Test with a synthetic chunk, offset fixed
- [ ] Category chunk decoded or recorded as unused

## Out of Scope
Library UI.

## Summary of Changes
None yet.
