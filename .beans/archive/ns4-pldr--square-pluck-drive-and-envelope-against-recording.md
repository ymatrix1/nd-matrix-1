---
# ns4-pldr
title: 'Square pluck: Filter Drive 2nd harmonic and envelope rates against a recording'
status: completed
type: task
priority: high
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context
A forum recording of a Stage 4 shows a slower decay and a 2nd harmonic the native engine lacks.

## Higher Goal
The native synth envelope and filter shape match the firmware.

## Acceptance Criteria
- [x] Recording, LLE and native compared on the same program.
- [x] Causes separated: envelope rate tables and the Filter Drive stage.
- [x] Drive stage ported per filter type; the 2nd harmonic matches the LLE at the attack on LP24 (opt-in).
- [x] Filter envelope floor under `--synth-fw-adr-law` removed, checked against the LLE.
- [x] Arpeggiated SUB step and sample pad brightness measured.

## Out of Scope
Default flips; the settled rate tables flip (PR 1314).

## Summary of Changes
Research note with numbers only. `fw_voice_drive` takes the filter type: non-ladder words and table, Drive 0 bypass.

Forum recordings (`docs/research/forum-recordings-hardware-vs-models.md`): `tools/arp_note_search.py` finds the held keys of an arpeggio by render and compare; arpeggiated SUB step and sample pad compared with the core and the LLE. No constant tuned, no default changed.
