---
# ns4-fg23
title: '`.nsmp4` author is always empty: the parser reads two bytes early'
status: in-progress
type: bug
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): `cbin/sample.rs` reads offset 74 of the `hdr` chunk, the text starts at 76. 191 of 195 factory files have one.

## Higher Goal
The library shows the sound's author.

## Acceptance Criteria
- [x] Test with a synthetic chunk, offset fixed
- [ ] Category chunk decoded or recorded as unused

## Out of Scope
Library UI.

## Summary of Changes
- Fixed `parse_hdr_chunk` in `crates/nord-core/src/cbin/sample.rs` to read the `\0hdr` author slice from `76..108` instead of `74..106`, tagged `EMPIRICAL` against `docs/research/file-feature-gaps.md`.
- Added `test_parse_hdr_chunk_reads_author_at_offset_76` (fails before fix, passes after).
- Updated `docs/specs/cbin-and-presets.md` section 5.3 with the corrected offset.
- Left the `\0cat` chunk (8 bytes, currently skipped) criterion open because local firmware and factory `.ns4b` files are absent in this worktree to trace whether the ARM reads it.

## Triage 2026-12-29

State at main `48c07c6b`: partial. The `\0cat` chunk is skipped, neither decoded nor recorded as unused.
