---
# ns4-cdem
title: 'Lo-Fi, horns, quintet and Symphobia demos against the core'
status: completed
type: task
priority: normal
created_at: 2026-12-26T14:30:00Z
updated_at: 2026-12-26T22:00:00Z
parent: ns4-tg1t
---

**Context**: Nord publishes demos for these sound collections (D331).

**Higher Goal**: Compare the core and the LLE with the instrument.

**Acceptance Criteria**
- [x] Demos and Stage 4 downloads fetched outside the repository and deleted afterwards.
- [x] Core renders scored with `tools/score.py`; one research note with derived numbers.
- [x] LLE comparison with the OS v1.66 update and `--sample-sty`, port gaps listed (no constant changed).

**Out of Scope**: Tuning any constant to a demo; porting the sample velocity blend.

**Summary of Changes**: [collection-demos](../docs/research/collection-demos.md), `tools/demo_salience.py`, and a `score.py` pair id fix. Second pass: core against LLE, [data](../docs/research/data/collection-demos-lle.csv).
