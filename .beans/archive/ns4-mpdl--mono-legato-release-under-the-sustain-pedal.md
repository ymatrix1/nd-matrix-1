---
# ns4-mpdl
title: Mono and Legato release under the sustain pedal as the ARM does
status: completed
type: task
created_at: 2026-12-23T19:40:00Z
updated_at: 2026-12-23T20:00:00Z
parent: ns4-lle1
---

## Context

[synth-sustped](../../docs/research/synth-sustped.md) left Mono and Legato under the pedal unsettled (audit G24).

## Higher Goal

The synth voice logic follows the firmware.

## Acceptance Criteria

- [x] Sustain and sostenuto run on the ARM harness in Mono and Legato, all three priorities.
- [x] The one difference is ported under `--firmware-sustain-hold`, default renders unchanged, with tests.

## Out of Scope

Envelope retrigger, the arpeggiator, KB Hold, a default flip.

## Summary of Changes

`synth/pedal_release.rs`, `engine/sustain_hold.rs::release_lifted`, `tools/arm_voice_mode.py pedal`, section 5 of the research note and the decision record.
