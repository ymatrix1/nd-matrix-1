---
# ns4-stgd
title: 'Settled rates off: three clips get worse, and the default leaves the firmware'
status: todo
type: bug
priority: normal
created_at: 2026-12-27T20:00:00Z
updated_at: 2026-12-27T20:00:00Z
---

**Context**: sine_pluck, lead_crunch and sci_fi_80s score worse with the settled rate tables off; the full-machine amp reading matches the settled tables (docs/research/settled-rates-off-guard.md).

**Higher Goal**: Every clip that a default change makes worse has a known cause.

**Acceptance Criteria**
- [ ] The cause is traced to a firmware path or a recording limit
- [ ] No constant is tuned to the clip

**Out of Scope**: reverting the default.
