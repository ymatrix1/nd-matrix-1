---
# ns4-q7fe
title: Native synth filter far under the LLE on some programs
status: todo
type: bug
priority: normal
created_at: 2026-12-26T09:00:00Z
updated_at: 2026-12-26T09:00:00Z
parent: ns4-lle1
---

## Context
[w15-synth-probes](../docs/research/w15-synth-probes.md) s5: Danceflr Peak MW and Dramatic Opening are 20 and 47 dB under the census median, and come back to -3 and -4 dB with the filter off on both sides. No existing option explains them.

## Higher Goal
Make the fast synth engine sound like the firmware.

## Acceptance Criteria
- [ ] Cutoff and filter envelope words of both programs traced against the native filter
- [ ] Filter ablation run over every synth program with `level_rel` under -10 dB
- [ ] Opt-in fix with a test, or a research note that says why not

## Out of Scope
Default flips without the owner's OK.

## Summary of Changes
None yet.
