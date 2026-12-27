---
# ns4-ucmp
title: 'Build the Modern UI from components'
status: completed
type: task
priority: normal
created_at: 2026-12-27T02:45:00Z
updated_at: 2026-12-27T02:45:00Z
---

## Context
The Modern UI widgets lived in one 1300-line file with literal sizes, and the shell in one 1400-line file.

## Higher Goal
Alignment fixes and UX tests need controls with typed inputs and outputs and shared tokens.

## Acceptance Criteria
- [x] Each control and container is its own module with typed props and events
- [x] Sizes, radii, type sizes and component colours are theme tokens
- [x] Component gallery with geometry, snapshot and event tests
- [x] Painted output is identical before and after (shape dump and screenshots)

## Out of Scope
Alignment changes and control moves (stacked follow-up). Splitting the Organ, Piano and Effects bays, which open control PRs edit.

## Summary of Changes
`modern_ui/components`, `modern_ui/shell`, `theme/tokens.rs`, the Synth bay as a directory module, `widgets.rs` as the adapter.
