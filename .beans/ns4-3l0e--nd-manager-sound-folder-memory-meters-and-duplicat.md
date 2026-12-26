---
# ns4-3l0e
title: 'nord-manager: sound folder, memory meters and duplicate finder (from kalvinviana/nd-4- PRs 3, 4, 6)'
status: in-progress
type: task
created_at: 2026-12-05T11:45:41Z
updated_at: 2026-12-26T03:00:00Z
parent: ns4-ndmg
---

## Context
Fork PRs kalvinviana/nd-4- #3 (sound folder, 2 GB / 1 GB meters, closest-size match, sound report), #4 (folder as installed packs, I..Z pack banks) and #6 (duplicate finder) were not brought yet.

## Higher Goal
Plan the physical keyboard within its memory.

## Acceptance Criteria
- [ ] Review #3 core part (nord-core cbin/sound_folder.rs, sound_names.rs) separately from UI (not done: the fork was not readable from the session; written from the bean title instead)
- [ ] Confirm memory unit (binary GB) against Nord Sound Manager
- [ ] Decide pack banks I..Z against the modern_ui bank model
- [ ] Port on top of the modern_ui, renumber decisions (fork used D277, main is past D281)

## Out of Scope
3D panel view (fork #5) and framed window / settings (fork #7): they overlap modern_ui.

## Summary of Changes
- Sound folder view, piano and sample memory meters, duplicate finder in `nord-manager`; core in `cbin/sound_{folder,memory,duplicates}.rs` (`docs/specs/library-manager.md` s7).
- Memory units and pack banks stay ASSUMED (OQ101); the Factory Restore sizes rule out decimal gigabytes.
- Ported to the manager window, not to `modern_ui`.

2026-12-26 sweep: left: all four criteria; `crates/nord-core/src/cbin/` has no `sound_folder.rs` or `sound_names.rs` and `crates/nord-manager/src/` has no memory meter or duplicate finder. The memory unit needs a check against Nord Sound Manager.
