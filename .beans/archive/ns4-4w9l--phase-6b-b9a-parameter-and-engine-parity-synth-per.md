---
# ns4-4w9l
title: 'Phase 6b B9a: parameter and engine parity - synth per layer'
status: completed
type: task
created_at: 2026-11-12T21:36:10Z
updated_at: 2026-12-25T00:00:00Z
parent: ns4-xc5n
blocked_by:
    - ns4-xhbf
---

## Context
Hardware controls for synth per layer lack engine state or host parameters.

Plan: `docs/ROADMAP.md` Phase 6b, `docs/specs/control-inventory.md`, decision D15 in `docs/DECISIONS.md`, OQ8..OQ14 in `docs/OPEN-QUESTIONS.md`.

## Higher Goal
Every Nord Stage 4 front-panel control from the manual exists in the emulator with a layout rect, a renderer and a binding (Bound, UiOnly or Unsupported), drawn as a 2.5D panel shared by the standalone app and the plugin editor.

## Acceptance Criteria
- [x] Missing engine state and host params added (additive IDs only, nested params_*.rs files)
- [x] Real-time rules hold (no allocation/locks in process_block)
- [x] Unit tests per new parameter; specs updated

## Out of Scope
- Redistributing Clavia photos, manuals or firmware; `.reference/` stays git-ignored
- Renaming or removing host parameter IDs shipped by the DAW plugin (stable contract)

## Summary of Changes

2026-12-23: no synth control is `Unsupported` any more ([control-inventory](../docs/specs/control-inventory.md) s10). Remaining: host parameters for `Octave`, `OscEnvAttack`, `OscEnvDecay`, `Detune` and `FilterModel` (`crates/nord-plugin/src/editor/modern_coverage_tests.rs` `SYNTH_PARAM_UI_ONLY`) and for Synth KB ZONE and Aux KB (`UI_ONLY`).

2026-12-23: Arp / Gate preset dial readout, step codes and `synthp_step_tie_*` done (`ns4-xo2v`). The host parameters listed above are still missing.

2026-12-25: added `syntht_{octave,osc_env_attack,osc_env_decay,detune,filter_model}_{1,2,3}` and `zone_kb_5..7`; the editor writes the Synth Aux KB LEDs to `auxkb_synth` / `auxkb_enable` and reads all of them back. Defaults equal the engine defaults.
