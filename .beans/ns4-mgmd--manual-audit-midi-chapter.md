---
# ns4-mgmd
title: 'Manual audit: close the MIDI chapter gaps'
status: in-progress
type: task
priority: high
parent: ns4-mnga
created_at: 2026-12-27T12:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
Chapter 10 (p.54-56) of [manual-audit-2026-12-27](../docs/research/manual-audit-2026-12-27.md). Many rows predate the MIDI outputs of the app and the plugin.

## Higher Goal
Every behaviour of the MIDI chapter works and has a test.

## Acceptance Criteria
- [x] Missing: preset Program Change received (M56-20..22, 26), preset change sent (M56-25), release velocity sent (M56-14)
- [x] Untested rows have a test (M56-13, 15)
- [x] Stale rows re-checked against main
- [ ] Missing: Extern and Aux KB values stored per program (M54-14, M55-06; belongs with the Menus storage work)
- [ ] Panel actions and morphs sent as CC / NRPN (M54-04, M55-16, M56-10, M56-31)
- [ ] CC / NRPN receive of the panel parameters (M54-03, M55-17, M56-32; Appendix II work)
- [ ] Extern layer octave control (M54-10), Extern note off release velocity (M56-14)
- [ ] "external" mark on the Master Clock (M55-13), clock and Echo defaults (M55-12, M55-14)
- [ ] An on-screen Live control, so M56-24 can be reached from the app

## Out of Scope
The physical instrument; firmware checks of the preset Program Change behaviour.

## Summary of Changes
- Opt-in "Preset and Live Program Change" (Settings, MIDI): preset banks MSB 2-4 are loaded and sent. The Live slot send is wired but no control reaches it (M56-24 stays partial). A section that is off stays off.
- The keyboard path transmits the release velocity.
- Tests for keyboard controller transmit, organ velocity, release velocity on MIDI In, Extern channel.
- Spec: the plugin MIDI learn limit on saved controller positions.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1974. #1974 and #1978 cover per program Extern and Aux KB; CC/NRPN, clock and Echo defaults, Live control remain.
