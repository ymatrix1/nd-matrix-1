---
# ns4-sgin
title: 'Settings and inspector leftovers'
status: todo
type: task
priority: low
created_at: 2026-12-30T15:30:00Z
updated_at: 2026-12-30T15:30:00Z
---

## Context
The "Load Live slots from the backup" button wording and the Settings screenshots show the old layout (`crates/nord-gui/src/modern_ui/overlays/settings.rs`). `tools/ns4_inspect.py` decodes `.ns4t` without a schema check. `docs/research/program-globals.md` and possibly `opt-in-default-audit.md` cite stale -78 dB figures. The #1981 review left two doc points.

Found by a review of the cloud sessions before archiving them, at main `ed0aecf6f`.

## Higher Goal
No stale UI text, docs or unchecked decode.

## Acceptance Criteria
- [ ] Button wording and screenshots updated or dropped with a reason
- [ ] `.ns4t` schema check added with a test
- [ ] Stale -78 dB figures corrected
- [ ] The two #1981 review doc points handled

## Out of Scope
Anything not named above.

## Summary of Changes
None yet.
