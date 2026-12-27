---
# ns4-rsm1
title: 'Reopened project loses sounds from merged banks and dropped files'
status: completed
type: bug
created_at: 2026-12-27T16:00:00Z
updated_at: 2026-12-27T16:00:00Z
---

## Context
Issues #1222 and #1779. Their main bugs are fixed (PR #1115, PR #1789). Two sound sources are still lost on reopen: an entry of a merged `.ns4b` and a file opened on its own.

## Higher Goal
A reopened DAW project plays what was saved.

## Acceptance Criteria
- [x] A dropped piano file loads again on reopen
- [x] A bank picked from a merged `.ns4b` is recorded with its file
- [x] A program or preset sound only a merged bank holds is found on reopen

## Out of Scope
- Reopen with no library file at all; a real DAW run; `program_hold` (legacy project restore, another session)

## Summary of Changes
`BankRef` stores where a picked bank comes from; the library worker reads dropped files and merged banks.
