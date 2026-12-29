---
# ns4-4qrk
title: Firmware parity audit follow-ups (2026-12)
status: in-progress
type: epic
priority: high
created_at: 2026-12-18T22:05:12Z
updated_at: 2026-12-29T01:00:00Z
---

**Context**: docs/research/firmware-parity-audit.md ranks the default-path differences from the firmware by audible impact (384 factory programs, 39 flags, host rates, health).

**Higher Goal**: the native core matches the firmware v1.66 on the default path.

**Acceptance Criteria**
- [ ] Each child bean below is completed or scrapped with a recorded reason.

**Out of Scope**: default flips without D22 evidence.

2026-12-23: children still open: `ns4-3o4j`, `ns4-7l7r`, `ns4-85lr`, `ns4-gf6r`.

2026-12-26 sweep: left: children `ns4-3o4j`, `ns4-7l7r`, `ns4-85lr` and `ns4-gf6r` are still open; each needs a hardware clip, a local rate sweep or a level run.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Umbrella: waits on its children.** Children 7l7r, 85lr, gf6r and flic are still open. Correction: The note lists ns4-3o4j as open, but it is completed and archived; ns4-flic (parent ns4-4qrk) is not listed.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Epic: children 7l7r, 85lr, flic, gf6r, wn15 open.
