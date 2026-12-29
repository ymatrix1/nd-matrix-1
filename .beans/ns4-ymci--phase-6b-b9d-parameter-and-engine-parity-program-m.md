---
# ns4-ymci
title: 'Phase 6b B9d: parameter and engine parity - program, menus and Extern'
status: in-progress
type: task
created_at: 2026-11-12T21:36:10Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-xc5n
blocked_by:
    - ns4-xhbf
---

## Context
Hardware controls for program, menus and Extern lack engine state or host parameters.

Plan: `docs/ROADMAP.md` Phase 6b, `docs/specs/control-inventory.md`, decision D15 in `docs/DECISIONS.md`, OQ8..OQ14 in `docs/OPEN-QUESTIONS.md`.

## Higher Goal
Every Nord Stage 4 front-panel control from the manual exists in the emulator with a layout rect, a renderer and a binding (Bound, UiOnly or Unsupported), drawn as a 2.5D panel shared by the standalone app and the plugin editor.

## Acceptance Criteria
- [ ] Missing engine state and host params added (additive IDs only, nested params_*.rs files)
- [ ] Real-time rules hold (no allocation/locks in process_block)
- [ ] Unit tests per new parameter; specs updated

## Out of Scope
- Redistributing Clavia photos, manuals or firmware; `.reference/` stays git-ignored
- Renaming or removing host parameter IDs shipped by the DAW plugin (stable contract)

## Summary of Changes
Part 2 (branch `feat/aux-pedals-extern`): `MidiEvent::PitchBend`; engine Aux KB (`engine/aux_kb.rs`), pedals with SUSTPED/PSTICK, half pedaling, Swell, control/rotor/foot switch (`engine/pedals.rs`), Extern output queue (`engine/extern_out.rs`); host params `ped_*` and `auxkb_*` (`aux_pedal_params.rs`). Remaining: Extern host params and plugin MIDI output port, Organ/Piano pitch bend, Echo Global To Extern, Extern device filters, Triple Pedal left/middle assignments, program/menu state (Sound/Output menu values).

2026-12-24: the `Remaining` list in the Summary is older than the B9 audit in `docs/ROADMAP.md` (2026-12-23: output routing, MIDI filters, Extern and pitch bend have code and tests; what is left is under `ns4-4w9l` and `ns4-h7he`). Program commands without a host parameter are listed with reasons in `UI_ONLY` (`crates/nord-plugin/src/editor/modern_coverage_tests.rs:33`). The criteria were not rechecked one by one.

2026-12-26 sweep: left: Extern layer host params (bank, program, CC, send-on-load are listed as UI only in `menu_ui_only::UI_ONLY`) and a plugin MIDI output port (`MIDI_OUTPUT` is not set in `nord-plugin/src/lib.rs`). Echo Global To Extern and the Extern device filters now have host params (`midi_menu_params.rs`).

2026-12-26 (W19): Extern layer host parameters (`midix_xon` .. `midix_sol`), menu and editor mapping with read-back, and the MIDI output encoder (`nord-plugin/src/midi/out.rs`) are in. Left: connect it in `nord-plugin/src/lib.rs` (`MIDI_OUTPUT = MidiConfig::MidiCCs`, `midi::send_midi_out` per segment in `process()`); not edited while open PR #1371 changes that file. Also `MultitimbralPerLayer` channels 4..6 call the Synth layers directly and skip Extern.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** The plugin sends the engine MIDI output since a4edf83c (2026-12-27). Full remainder: MultitimbralPerLayer channels 4..6 skip Extern, and the three criteria are not rechecked.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Multitimbral channels 4 to 6 skip Extern; criteria 1 and 3 unchecked.
