---
# ns4-i7ba
title: Modern GUI FX and program commands reach the plugin host
status: completed
type: task
created_at: 2026-12-18T01:00:19Z
updated_at: 2026-12-26T03:00:00Z
---

## Context
The VST editor is the modern GUI. Its effects bay sends SetFxMod1/Mod2/Eq/Delay/Reverb, which map_command rejected, so Mod/Delay/EQ/Reverb knobs did nothing in the plugin. TRANSP, LAYER SCENE II, SPLIT and the scanner chips were dropped too, and the FX tab passed its own focus value as a slot.

## Higher Goal
Every control of the modern GUI either reaches the host or is listed UI-only with a reason (test-enforced).

## Acceptance Criteria
- [x] Failing coverage test over the modern GUI sources
- [x] FX, Transpose, Scene II, Split, Scanner mapped
- [x] FX tab slot fixed, host read-back uses it
- [x] Render test: Delay, Drive/EQ, Reverb change Piano A audio
- [x] Per-layer FX bypass (needs host param + engine flag)
- [x] Host params for Synth Octave and osc-env attack/decay

## Out of Scope
New host parameters (listed in the PR).

## Summary of Changes
- Coverage: `crates/nord-plugin/src/editor/modern_coverage_tests.rs` `every_command_of_the_modern_gui_reaches_the_host_or_is_listed_ui_only`.
- FX, Transpose, Scene II, Split, Scanner: `editor/map_fx.rs`, `editor/map_program.rs`; FX slot through `chain_of_slot`.
- Audio: `editor/modern_render_tests.rs` `delay_mix_and_feedback_from_the_modern_bay_change_the_piano`, `amp_drive_and_eq_change_the_piano`, `reverb_mix_changes_the_piano`; per-layer bypass `rack_power_bypasses_a_loud_delay_and_reverb_and_back`.
- Synth Octave and osc-env attack / decay: PR #1571 (merged 2026-12-25, CI result green): `synth_tone_params.rs`, `editor/map_synth.rs`, `per_layer_params_tests.rs`.
