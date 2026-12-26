---
# ns4-sb8f
title: 'Perf: FX pool for blocks under 32 frames (#691)'
status: completed
type: task
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
parent: ns4-xc5n
---

## Context
`MIN_PARALLEL_FRAMES = 32` kept low latency buffers on one core.

## Higher Goal
Workers help at the buffer sizes players use for low latency.

## Acceptance Criteria
- [x] 8, 16, 24, 32 measured, typical and worst, 3 workers, paced, alternated; 64 and 128 checked
- [x] Threshold changed as the data support (8), decision D1274
- [x] `ns4 bench` hashes and `render_hash` equal

## Out of Scope
- One fork/join for both stages
- Ranges under 8 frames, Windows, macOS, DAW

## Summary of Changes
`MIN_PARALLEL_FRAMES` 32 to 8 (`worth_waking`), spec, research section 7, D1274.
