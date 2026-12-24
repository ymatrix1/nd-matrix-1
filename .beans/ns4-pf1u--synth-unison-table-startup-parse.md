---
# ns4-pf1u
title: 'Synth: parse the unison rows once at the first SynthLayer::new'
status: completed
type: task
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context
`SynthLayer::new` builds the unison table on first use. `words_under` scanned the whole P-word capture (9,649 rows) once per type and unison setting.

## Higher Goal
A faster engine start (plugin load, standalone start, test runs).

## Acceptance Criteria
- [x] The rows are parsed once; a test compares every type and setting with the old line-prefix scan
- [x] First `SynthLayer::new`, release, median of 41 processes: 48.6 ms before, 8.9 ms after
- [x] `render_hash`, `program_sweep` (72 factory programs) and `ns4 bench` hashes unchanged

## Out of Scope
The rest of `SynthLayer::new` (wavetable bank).

## Summary of Changes
`synth/p_unison.rs`: `unison_rows()` parses the Unison rows once; `words_under` filters them.
