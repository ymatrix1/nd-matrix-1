---
# ns4-e4ln
title: 'Perf: two-lane E40 arithmetic for the firmware reverb (#691)'
status: completed
type: task
created_at: 2026-12-22T00:00:00Z
updated_at: 2026-12-22T00:00:00Z
parent: ns4-xc5n
---

## Context
Issues #691 and #654: the firmware reverb is the main cost of heavy presets. `simd-eval-691` left two-lane `E40` arithmetic as not prototyped.

## Higher Goal
Cheaper blocks with bit-identical output.

## Acceptance Criteria
- [x] Profile of where the reverb time goes
- [x] Two-lane arithmetic prototyped and measured (not adopted: no gain)
- [x] `ns4 bench` hashes and `render_hash` equal `main`
- [x] Differential test of old against new arithmetic

## Out of Scope
- The reverb's public interface, block processing, build settings

## Summary of Changes
`E40` rounding uses one carry instead of a compare chain. SIMD lanes not adopted. Numbers in `docs/research/fw-reverb-e40-lanes-691.md`, D1100.
