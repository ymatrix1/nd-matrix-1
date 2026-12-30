---
# ns4-pcx7
title: 'Program change clicks on sounding voices under three newer defaults'
status: todo
type: bug
priority: high
created_at: 2026-12-28T18:00:00Z
updated_at: 2026-12-28T18:00:00Z
parent: ns4-4qrk
---

## Context
`click_sweep` program scenario (parameters change under sounding voices, sounds kept). Steps of 0.8 to 1.4 full scale that go away when one switch is opted out: `Phil Pad` 1.39 and `Saw Horn` 1.17 (`--legacy-mod2-fw-rate`), `Taped Section` 0.81 (`--legacy-sample-pitch`), `J3 Super Sawz` 1.01 (`--legacy-synth-stage-unison`).

## Higher Goal
A program change does not click.

## Acceptance Criteria
- [ ] Each step explained against what the firmware does at a program change (ARM / LLE)
- [ ] Fix with a regression test per cause

## Out of Scope
Reverting defaults, fades with constants tuned by ear.

## Summary of Changes

Not started. Evidence: `docs/research/flip-integration-check-2026-12-28.md`.
