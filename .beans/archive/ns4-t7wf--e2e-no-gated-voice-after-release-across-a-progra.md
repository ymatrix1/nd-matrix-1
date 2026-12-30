---
# ns4-t7wf
title: 'E2E: every released key stops sounding after a program change'
status: completed
type: task
priority: high
created_at: 2026-12-29T04:00:00Z
updated_at: 2026-12-29T22:40:00Z
---

## Context
A held arpeggiator note stayed gated after a program change (bean `ns4-stv2`, found in PR #1999; fix and regression tests in draft PR #2007). Synth line coverage is high, but on `main` no test combines held keys, a program change and the release with the arpeggiator on ([test-coverage-2026-12-29](../docs/research/test-coverage-2026-12-29.md)).

## Higher Goal
No player action leaves a note that only a panic can stop.

## Acceptance Criteria
- [x] An engine test sweeps organ, piano and synth layers, arpeggiator off and on (with and without hold off), seamless change and cut: press, change program, release, render, assert no gated voice and a decaying tail.
- [x] Sustain and sostenuto pedal cases are included.
- [x] The sweep uses synthetic programs, so CI runs it.

## Out of Scope
The arpeggiator fix and its regression tests (`ns4-stv2`, PR #2007).

## Summary of Changes

`crates/nord-core/tests/behaviour_release.rs` sweeps organ, piano and synth across a program change (seamless and cut) with the sustain and sostenuto pedals, held keys carried onto, off and between running arpeggiators (with the fix of `ns4-stv2`), and the arpeggiator modes and KB Hold without a change. All synthetic, so CI runs it.
