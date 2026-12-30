---
# ns4-kn0b
title: 'Controls the audibility audit left silent or unmeasured'
status: todo
type: task
priority: normal
created_at: 2026-12-30T01:00:00Z
updated_at: 2026-12-30T01:00:00Z
---

## Context
`docs/research/control-audibility-audit.md` measured 266 panel edits through the standalone's command path. Its clear bugs (knobs dead after a program load) are fixed with it; these are left.

## Higher Goal
A control the panel shows is heard, or the panel says why not.

## Acceptance Criteria
- [ ] Owner: the Effects tab can address a layer that is not heard, or barely (TWIN report: tab Syn C on A:11, at most 0.6 dB of the mix). Choose a UX cue: (a) tab label dimmed with `off` when its layer is silenced, (b) a signal light on the tab while its chain puts out sound, (c) flash the layer's card while an effect knob of its tab moves
- [ ] Owner: the bay opens on the Syn tab when the program has an active Synth layer; keep, or open on the Piano tab
- [ ] LFO to OSC CTRL on the native Super Saw does nothing (firmware law needed)
- [ ] Gate ENV knob has no effect under the default firmware gate (`docs/specs/synth-engine.md`); hide it, or change the default (owner, D22)
- [ ] Plugin: the Delay Beats host parameter does not replace a loaded program's stored delay word
- [ ] Measure the piano type, TIMBRE, KB TOUCH and Sample TIMBRE with a real library

## Out of Scope
String Res (D2034, `ns4-wlko`), MIDI CC59 (`ns4-cc59`).

## Summary of Changes
