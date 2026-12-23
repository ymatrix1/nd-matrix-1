---
# ns4-oqsv
title: 'OQ7: derive the assumed synth scales from the firmware'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
The owner asked whether items marked as needing the real keyboard can come from the firmware, LLE or SHARC oracle.

## Higher Goal
The native synth matches the firmware without hardware captures.

## Acceptance Criteria
- [x] Status of every item of the sweep plan against `main` and the open PRs.
- [x] File offsets checked by firmware recall.
- [x] Vibrato rate unit measured; port opt-in where it differs.

## Out of Scope
Sample-voice glide and vibrato (PR 1347), WAVE bank (PRs 1259, 1313), LFO, default flips.

## Summary of Changes
`tools/arm_program_synth_fields.py` with tests and data; vibrato rate law under `--synth-vibrato-law` with tests; research note, spec, OQ7, ROADMAP, sweep plan, audit.
