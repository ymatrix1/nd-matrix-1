---
# ns4-npfc
title: A malformed .npno frame count aborts the process
status: completed
type: bug
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

**Context**
`decode_npno_stroke` passed the `u32` `total_frames` word of the file to `Vec::with_capacity`.

**Higher Goal**
A malformed piano file is an error, never a crash.

**Acceptance Criteria**
- [x] A frame count the pages cannot hold returns an error
- [x] The reservation never exceeds what the pages decode to
- [x] Test that fails without the fix

**Out of Scope**
`piano.rs`; other decoders.

**Summary of Changes**
Bound and reservation in `cbin/piano_sample.rs`; spec 5.2 updated.
