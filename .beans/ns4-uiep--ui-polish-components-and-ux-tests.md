---
# ns4-uiep
title: 'Modern UI: alignment and polish on the current design, as components, with UX tests'
status: in-progress
type: epic
priority: high
created_at: 2026-12-27T03:30:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
Owner, 2026-12-27: "it is to improve it, not redo it from 0", "fix a lot of alignments, positions", "pixel perfect", "validate UX with tests", "do the UI like react, via components" (translated from Portuguese). The UI is egui, so components mean Rust widgets with typed input, events out and theme tokens. A redesign proposal (PR 1814) was rejected.

## Higher Goal
The existing UI looks finished and stays that way.

## Acceptance Criteria
- [x] Component refactor first, with identical rendering (#1829)
- [ ] Sizes and spacing come from theme tokens, not literals
- [x] Component gallery with snapshot tests (#1829, components/gallery/snapshots)
- [ ] Geometry, walkthrough and image snapshot tests in CI
- [ ] Alignment and position fixes, with before and after screenshots shown to the owner before merge
- [x] Duplicated sections and controls listed; moves only where they make sense (#1833, docs/research/ui-polish-audit.md)

## Out of Scope
A redesign. Copying art from other plugins.

## Summary of Changes

## Triage 2026-12-29

State at main `48c07c6b`: partial. Theme tokens, image snapshots, owner sign off (#1973 and #1954 cover parts).
