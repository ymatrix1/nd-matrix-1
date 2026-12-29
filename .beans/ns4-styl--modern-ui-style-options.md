---
# ns4-styl
title: 'Modern UI: style options behind design tokens, for the owner to pick'
status: in-progress
type: task
priority: high
created_at: 2026-12-27T15:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-uiep
---

## Context
Owner, 2026-12-27: "We still have to improve the UI, it is not very professional yet. It would be good to open a session with UI style options" (translated from Portuguese).

## Higher Goal
A look as finished as a commercial plug-in, chosen by the owner.

## Acceptance Criteria
- [x] Four distinct styles of the existing layout behind design tokens
- [x] Screenshots at one size and state, plus a comparison sheet
- [x] Default unchanged
- [x] Geometry and contrast tests for every style
- [ ] Owner picks a style

## Out of Scope
A layout change, new fonts or images, changing the default.

## Summary of Changes
`theme/skin.rs` and `--ui-style`; details in `docs/research/ui-style-options.md`.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Pick a style. #1994 keeps current as default: if that is the pick, this can close.
