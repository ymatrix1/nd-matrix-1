---
# ns4-pfsc
title: 'Piano FX1 front: Sidechain Whl II gets brighter than the hardware'
status: todo
type: bug
priority: normal
created_at: 2026-12-27T20:00:00Z
updated_at: 2026-12-27T20:00:00Z
---

**Context**: super_lp24_sidechain scores 3.67 to 4.14 with the piano FX1 word in front of the inserts; which insert adds the brightness is not isolated (docs/research/piano-fx1-front-default-guard.md).

**Higher Goal**: Every clip that a default change makes worse has a known cause.

**Acceptance Criteria**
- [ ] The cause is traced to a firmware path or a recording limit
- [ ] No constant is tuned to the clip

**Out of Scope**: reverting the default.
