---
# ns4-uipx
title: 'Fix Modern UI alignment and add geometry tests'
status: completed
type: bug
priority: high
created_at: 2026-12-27T03:00:00Z
updated_at: 2026-12-27T03:00:00Z
---

## Context
The owner asked for a studio quality pass over alignment and positions of the Modern UI.

## Higher Goal
The UI stays the same and reads as one aligned design, checked by tests.

## Acceptance Criteria
- [x] Defects listed in docs/research/ui-polish-audit.md with their result
- [x] Geometry and rectangle snapshot tests in `cargo test`
- [x] Before and after crops

## Out of Scope
Fitting the four bays on 14 inch screens (#1779), Inline scrolling, a redesign.

## Summary of Changes
Tokens for bar, chip, caption and knob sizes; equal bay heights; organ rows on one column; light theme piano state; `tests/ux_geometry.rs`.
