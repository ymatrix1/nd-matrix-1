---
# ns4-hud1
title: 'Phase 6b B11: plugin editor (nih_plug_egui)'
status: in-progress
type: task
created_at: 2026-11-12T21:36:11Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-xc5n
blocked_by:
    - ns4-q6p7
    - ns4-0sud
    - ns4-9h25
    - ns4-otuf
    - ns4-z6fi
    - ns4-irgv
    - ns4-hcuh
    - ns4-jpgx
---

## Context
nord-plugin has no editor.

Plan: `docs/ROADMAP.md` Phase 6b, `docs/specs/control-inventory.md`, decision D15 in `docs/DECISIONS.md`, OQ8..OQ14 in `docs/OPEN-QUESTIONS.md`.

## Higher Goal
Every Nord Stage 4 front-panel control from the manual exists in the emulator with a layout rect, a renderer and a binding (Bound, UiOnly or Unsupported), drawn as a 2.5D panel shared by the standalone app and the plugin editor.

## Acceptance Criteria
- [x] editor module with a PanelSink over ParamSetter (`crates/nord-plugin/src/editor/`)
- [x] Resizable (panel 1560x420, scaled and letterboxed; the corner handle cannot lock the aspect), HiDPI via host scale, size saved in `editor-state`
- [ ] Loads in Reaper and Bitwig with evidence

## Out of Scope
- Redistributing Clavia photos, manuals or firmware; `.reference/` stays git-ignored
- Renaming or removing host parameter IDs shipped by the DAW plugin (stable contract)

## Summary of Changes (partial)
- nord-gui gains an `app` feature (default on) gating cpal, midir, eframe; the plugin uses it with default features off. egui 0.31.1 is shared with nih_plug_egui, so no version change.
- Editor module: ParamSink (AudioCommand to host parameter writes), probe-derived coverage and dimming, read-back, lock-free keybed queue into process(), persisted size.
- Open: loading in Reaper and Bitwig (no DAW available), see docs/plugin-editor.md.

2026-12-24: the editor now draws the Modern UI (`render_modern_ui`) with default size 1280 x 820 (`crates/nord-plugin/src/editor/draw.rs:30`), so `panel 1560x420` above is historical. Of `blocked_by`, `ns4-0sud`, `9h25`, `otuf`, `z6fi`, `irgv`, `hcuh` and `jpgx` are scrapped ([D1207](../docs/decisions/D1207-scrap-the-classic-25d-panel-tasks.md)) and `ns4-q6p7` is completed. Still open: Reaper and Bitwig.

2026-12-26 sweep: left: load in Reaper and Bitwig with evidence (needs those hosts). FL Studio loads do not meet this box.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: owner's PC, DAW or private files.** Load the plugin in Reaper and Bitwig with evidence; needs those DAWs.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Reaper and Bitwig load evidence (#1971 covers REAPER binding checks only).
