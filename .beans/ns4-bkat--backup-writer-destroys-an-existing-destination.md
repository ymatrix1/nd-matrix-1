---
# ns4-bkat
title: The backup writer destroys an existing destination on error
status: completed
type: bug
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

**Context**
`rewrite_backup_file` truncated the destination before validating the edits and removed it on error. A destination hard linked to the input emptied the input.

**Higher Goal**
Writing a backup never loses data.

**Acceptance Criteria**
- [x] A failed rewrite leaves an existing destination unchanged
- [x] A destination hard linked to the input does not change the input
- [x] Tests that fail without the fix

**Out of Scope**
Other file writers.

**Summary of Changes**
New `cbin/atomic_file.rs` (temporary file in the same directory, rename on success); spec 5.5 updated.
