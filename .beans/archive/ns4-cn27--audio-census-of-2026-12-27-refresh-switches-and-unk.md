---
# ns4-cn27
title: 'Audio census refresh: current main, every closing switch, unknown gaps'
status: completed
type: task
priority: high
created_at: 2026-12-26T21:00:00Z
updated_at: 2026-12-27T06:00:00Z
parent: ns4-tg1t
---

**Context**: [audio-remaining](../docs/research/audio-remaining.md) section 5 (census of 2026-12-26 at `4a39194d`) and its follow-ups.

**Higher Goal**: flip decisions rest on what each switch does to every program it changes, not only to the large gaps.

**Acceptance Criteria**
- [x] Census of the 384 factory programs rerun on current `main`.
- [x] Each closing switch of section 5.2 run over every program it changes, with closer and further counts.
- [x] The 14 unknown gaps and the regressions since 2026-12-24 explained or named as open.
- [x] `audio-remaining.md` tables updated and stale rows closed.

**Out of Scope**: hardware recordings; work of pull requests 1678 and 1689.

## Summary of Changes

Census rerun at `3332c278` (89 of 376 like-for-like comparisons inside the limits, 72 large gaps), 16 switches scored over every program they change, regressions split by side, 18 unknown gaps narrowed to the source or effects side. None of the unknowns is traced to a firmware path. PR 1595 was taken over later (orchestrator request) and is merged.
