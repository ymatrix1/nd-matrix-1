---
# ns4-stor
title: Store / Store As writes the whole program as .ns4p
status: completed
type: task
priority: high
created_at: 2026-12-27T12:00:00Z
updated_at: 2026-12-27T12:00:00Z
---

## Context
The Modern UI Save window kept only drawbars, cutoff and resonance. The program export also dropped Layer on/off, Scene II, Transpose, organ Vibrato/Chorus and KB Zone.

## Higher Goal
What the player hears when pressing Store is what comes back.

## Acceptance Criteria
- [x] Store / Store As in the standalone writes a `.ns4p` and loading the preset loads it
- [x] Unedited programs are written back bit identical
- [x] Layer scenes, Transpose, vibrato type and KB Zone read back by the v1.66 firmware

## Out of Scope
SUSTPED, PSTICK, KB Hold, GLOBAL effect flags, Aux KB and Extern settings (ns4-stop); file Store in the plugin.

## Summary of Changes
`engine/program_export_panel.rs`, `library/program_save.rs`, `modern_ui/program_store.rs`; spec `cbin-and-presets.md` 5.7; evidence `docs/research/program-store-recall.md`.
