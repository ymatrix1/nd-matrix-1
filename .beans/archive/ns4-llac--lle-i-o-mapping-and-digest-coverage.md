---
# ns4-llac
title: 'LLE I/O mapping and digest coverage'
status: completed
type: task
priority: normal
created_at: 2026-11-28T19:41:19Z
updated_at: 2026-12-24T19:30:00Z
parent: ns4-lle1
---

## Context
Audit rows A20, A22 of [`docs/research/lle-assumptions-audit.md`](../docs/research/lle-assumptions-audit.md).

Two gate-side items. (A22) The engine digest hashes `DM 0x90000..0x100000` per core and nothing else (`crates/nord-lle/src/engine.rs:315`, `docs/research/lle-engine-run.md:26`); PM, L2 and the SDRAM window are not hashed, but the FX delay lines live in the SDRAM window and tone tables in L2, so audio state sits outside the gate. (A20) The live I/O mapping holds placeholders: CC 64 / 66 / 67 / 11 as the pedals (`crates/nord-lle/src/input.rs:5`, `docs/specs/lle-io.md:35`), the plugin panel `id` as the parameter's index in `param_map()` with a `unit_to_u16` scale (`crates/nord-plugin/src/lle_bridge/mod.rs:232`, `lle-io.md:78`), OLED glass upright (`lle-io.md:34`), 512 LEDs (`lle-io.md:36`).

## Higher Goal
No `ASSUMED` tag is left on a constant the LLE output depends on where firmware, a public datasheet, a local recording or a hardware measurement can settle it, so the LLE output matches the real keyboard (epic `ns4-lle1`, audit [`docs/research/lle-assumptions-audit.md`](../docs/research/lle-assumptions-audit.md)).

## Acceptance Criteria
- [x] A mutation test changes one SDRAM word and one L2 word between ticks and fails while the digest ignores them; the digest then hashes those windows and `engine.rs:315` is retagged
- [x] The firmware's MIDI CC table is read for the pedals; `input.rs:5` and `lle-io.md:35` are retagged or the mapping is changed (CC 64 / 66 / 67 `VERIFIED`, CC 11 `VERIFIED` for the MIDI path, jack path open: [pedals-firmware](../docs/research/pedals-firmware.md))
- [x] The firmware control id table replaces the placeholder panel `id` for every parameter that is a pot; the rest are not forwarded, with the reason ([lle-io](../docs/specs/lle-io.md))
- [x] OLED orientation and LED count are checked against a video frame or the ARM render (RAM upright in the render, 640 LED positions; the glass mounting needs a video frame: OQ100)
- [x] Unit tests for every changed mapping (`input::tests::pedals_are_the_firmware_controller_numbers_and_values_pass_unchanged`, `lle_bridge::controls::tests`, `panel_pots::tests`, `tools/tests/test_arm_panel_controls.py`)
- [x] Every tag touched is changed in the doc comment next to the item and mirrored in its spec in the same PR (`.agents/rules/provenance-in-code.md`); what stays unresolved moves to `docs/OPEN-QUESTIONS.md`
- [x] The row is removed from the audit note, or its target tag is recorded there

## Progress 2026-12-05
Second item and its unit test done (pedals only; the digest window, control id table and OLED / LED items are untouched). Still open for the pedals: the jack path, Foot Switch A / B, CC 114 (OQ52), and the live wiring must reduce the sustain depth to 0 / 64 / 127 (`ns4-lle6`).

## Progress 2026-12-20
Pinned the A22 digest-window gap with `crates/nord-lle/tests/assumption_cross_checks.rs::core_digest_covers_dm_hash_but_not_sdram_window` (mutating `SDRAM_BASE` does not alter `core_digest`). Changing `core_digest` and regenerating golden digests is left for a dedicated PR.

## Progress 2026-12-24
First item done: `core_digest` walks `Core::hash_state` (all core state and memory; the L2 RAM is the SDRAM window in the model), and `state_mismatch` compares stack contents. The `GOLDEN` pin of `tier_tests` was re-recorded; local `lle_golden` pin files need `--write` again.

## Out of Scope
The GUI. Wiring panel events into ARM0 (`ns4-lle6`).

## Summary of Changes
- The plugin bridge sends the firmware's pot ids (`panel_pots.rs`, `lle_bridge/controls.rs`) instead of parameter indices; parameters without a pot are not forwarded.
- LED telemetry holds the 640 positions of the panel scan (was 512, ASSUMED).
- `tools/arm_panel_controls.py check` reproduces the ids, names, drawbar direction and LED polarity on OS v1.66.
- Open, recorded only: OLED glass mounting (OQ100, needs a video frame), pedal jacks (OQ52), parameter tapers against pot travel.
