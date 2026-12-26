---
# ns4-clkd
title: 'Click and cut detector with stress scenarios'
status: completed
type: task
priority: high
created_at: 2026-12-24T16:00:00Z
updated_at: 2026-12-24T16:00:00Z
parent: ns4-4qrk
---

## Context
The owner reports clicking audio. The engine had no click detector.

## Higher Goal
Name the causes so they can be fixed one by one, with a ratchet that keeps them fixed.

## Acceptance Criteria
- [x] Stress test: dense notes, pedal, voice stealing, program and parameter changes; synthetic fixtures in CI
- [x] Run on the 384 factory programs, results and probable causes in docs/research
- [x] Causes listed by severity, not fixed

## Out of Scope
Fixing the causes. Device underruns.

## Summary of Changes
`nord-core/src/click/`, `tests/click_stress.rs`, `click_sweep`, spec `click-detector.md`, research `click-detector.md`.
