---
# ns4-gm7x
title: Repair tests broken on main by crossed merges
status: completed
type: bug
priority: high
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-27T04:40:00Z
---

## Context
A run of the full gates and of the `nord-core` library tests with the local firmware images on merged `main` found tests that PRs merged close together had broken. PR 1854 repaired the failures without firmware while this work was open; what is left needs a local image.

## Higher Goal
`main` passes its tests, with and without the local firmware images.

## Acceptance Criteria
- [x] The three `synth::tests_boxxx_default` failures with the firmware image pass
- [x] The OLED strings test no longer reads a deleted file

## Out of Scope
Engine behaviour and defaults.

## Summary of Changes
- Boxxx default tests: the comparison layer starts from the current engine defaults, so later defaults (`fw_env_law_ladder`, and with an OS update file stage Unison, wave bank, ladder makeup) no longer fail them.
- OLED strings test: dropped the check of the deleted panel hint table.
- Sample voice EQ default: its readability check uses the file path the parser was given, like the other image defaults, so the option parser tests no longer depend on `NS4_WAVE_TABLES`.
