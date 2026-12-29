---
# ns4-plgd
title: 'Plugin engine takes the firmware defaults the standalone applies'
status: in-progress
type: bug
priority: high
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
Owner report: the plugin sounds much quieter than in the recordings. The plugin engine never applied `FirmwareOptions::default()`, which the standalone and CLI apply, so it lacked firmware routing and three synth switches.

## Higher Goal
The plugin, the standalone and the CLI render the same program the same way.

## Acceptance Criteria
- [x] A test fails without the fix and passes with it
- [x] Plugin, standalone and core levels measured over factory programs
- [ ] Owner listens to Farfisa II in the DAW

## Out of Scope
Changing the engine or firmware level defaults; an output trim control.

## Summary of Changes
`new_plugin_engine` applies `FirmwareOptions::from_args` with no flags; `firmware_defaults_tests.rs`; golden hash of `lle_bridge.rs` re-recorded; `daw-plugin.md`, D1925, `docs/research/plugin-level-compare.md`.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Listen to Farfisa II in a DAW.
