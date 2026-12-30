---
# ns4-cc59
title: 'MIDI CC59 (synth filter cutoff) changes nothing without a cutoff morph'
status: todo
type: bug
priority: high
created_at: 2026-12-29T20:00:00Z
updated_at: 2026-12-29T20:00:00Z
---

## Context
Found by the behaviour tests of `crates/nord-core/tests/behaviour_synth_controls.rs` at `fbc08ad5`: CC59 values 70, 40 and 110 render bit for bit alike. `engine/midi_dispatch.rs` writes `synth_cutoff_morph[*].base`; `engine/generate/mod.rs` copies the morph to `cutoff_hz` only when a wheel, pedal or aftertouch depth is non-zero. CC60 (resonance) also writes the layer and is heard. `engine/tests_cc_map.rs` checks the morph base only, so it passes.

## Higher Goal
An external controller moves the filter the player hears.

## Acceptance Criteria
- [ ] CC59 changes the sound above the floor with and without a cutoff morph
- [ ] The CC59 cases are added to `behaviour_synth_controls.rs`

## Out of Scope
The CC59 value law against the firmware.

## Summary of Changes
None yet.
