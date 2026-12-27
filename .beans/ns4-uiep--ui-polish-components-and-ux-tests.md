---
# ns4-uiep
title: 'Modern UI: alignment and polish on the current design, as components, with UX tests'
status: in-progress
type: epic
priority: high
created_at: 2026-12-27T03:30:00Z
updated_at: 2026-12-27T03:30:00Z
---

## Context
Owner, 2026-12-27 (pt-BR): "é pra melhorar ela nao refazer do 0", "corrigir muito alinhamentos, posições", "pixel perfect", "validar UX com testes", "fazer a UI como react via componentes". The UI is egui, so components mean Rust widgets with typed input, events out and theme tokens. A redesign proposal (PR 1814) was rejected.

## Higher Goal
The existing UI looks finished and stays that way.

## Acceptance Criteria
- [ ] Component refactor first, with identical rendering
- [ ] Sizes and spacing come from theme tokens, not literals
- [ ] Component gallery with snapshot tests
- [ ] Geometry, walkthrough and image snapshot tests in CI
- [ ] Alignment and position fixes, with before and after screenshots shown to the owner before merge
- [ ] Duplicated sections and controls listed; moves only where they make sense

## Out of Scope
A redesign. Copying art from other plugins.

## Summary of Changes
