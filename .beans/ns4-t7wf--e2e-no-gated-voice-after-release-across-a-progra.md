---
# ns4-t7wf
title: 'E2E: every released key stops sounding after a program change'
status: todo
type: task
priority: high
created_at: 2026-12-29T04:00:00Z
updated_at: 2026-12-29T04:00:00Z
---

## Context
A held arpeggiator note stayed gated after a program change (bean `ns4-stv2`, found in PR #1999; fix and regression tests in draft PR #2007). Synth line coverage is high, but on `main` no test combines held keys, a program change and the release with the arpeggiator on ([test-coverage-2026-12-29](../docs/research/test-coverage-2026-12-29.md)).

## Higher Goal
No player action leaves a note that only a panic can stop.

## Acceptance Criteria
- [ ] An engine test sweeps organ, piano and synth layers, arpeggiator off and on (with and without hold off), seamless change and cut: press, change program, release, render, assert no gated voice and a decaying tail.
- [ ] Sustain and sostenuto pedal cases are included.
- [ ] The sweep uses synthetic programs, so CI runs it.

## Out of Scope
The arpeggiator fix and its regression tests (`ns4-stv2`, PR #2007).

## Summary of Changes
