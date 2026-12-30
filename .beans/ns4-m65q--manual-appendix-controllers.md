---
# ns4-m65q
title: 'Manual appendices (M65 to M69): receive the Appendix II controllers'
status: in-progress
type: task
priority: high
created_at: 2026-12-27T12:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-mnga
---

## Context
[manual-audit-2026-12-27](../docs/research/manual-audit-2026-12-27.md), pages 65 to 76. Most missing rows are Appendix II numbers the engine does not receive. The firmware run ([midi-cc-firmware](../docs/research/midi-cc-firmware.md)) gives the parameter each number writes.

## Higher Goal
A controller or DAW that sends the manual's numbers moves the same parameters as on the instrument.

## Acceptance Criteria
- [x] Octave shifts, Synth pans, glide, tune, Osc Ctrl, the three envelopes, filter envelope amount, LFO rate and amount, arpeggiator rate, range and run are received under `--firmware-appendix-cc` (opt-in, D1877), with tests
- [x] Rows that earlier PRs delivered are updated with their tests (levels, NRPNs, MIDI out)
- [ ] The remaining rows below

## Out of Scope
Synth DSP. MIDI transmit of panel moves (MIDI chapter, the coordinator). CC 10, 45, 46, 58, 78, 106, 111 (PR 1836, merged).

## Remaining rows
| Rows | Why not here |
|---|---|
| M65-01 to M65-06 | A sample editor and `.nsmp` writer: far too large for a small PR |
| M66-03, M66-10 | Standalone 4 channel output and two simultaneous input ports: audio and MIDI host work |
| M68-09, 10, 16, 24, 31 | The engine has no section focus, Section Edit state or layer focus to set |
| M68-14, 15, 22, 23, 29, 30 | No section switch apart from the layer mask; the value encoding of the layer enables is not measured |
| M68-19 | Drawbar CCs for layer B and transmit |
| M68-21, 26 | NRPN 2:19 / 2:20 / 2:32 to 2:34 need vibrato sharing and piano selection handling |
| M68-37, M69-07, 13 | CC15, 28, 29 set no parameter in the ARM run; CC89 / 90 (M69-05) and CC113 / 30 (M69-11) do, see below |
| M69-05, 11 and the EQ gains of M69-08 | The engine stores an off effect unit as amount 0, so receiving the amount would switch it on; needs enable states. Mod rates (CC86 / 90) not wired |
| M68-43 (CC25), M68-46 (3:72, 3:74), M68-35 (3:20) | Not measured, or the engine keeps the mode inside one `ArpMode` |
| M69-01, 02, 08 | NRPNs measured but selection and effect type maps are not wired |
| M69-04 | Transmit |
| Every `partial` M68 row | Panel moves are not transmitted |
| Rows of the 25 controllers | Default on needs a measured value law and an owner approval |

## Summary of Changes
`engine/appendix_cc/` receives 25 controllers of Appendix II. 27 matrix rows updated. Decision D1877.

Effect controllers (2026-12-29): the ARM run shows CC 86, 89, 90, 93 to 95, 102 to 104, 107, 110 and 113 set parameters ([midi-cc-open-controllers](../docs/research/midi-cc-open-controllers.md)). CC 93, 94, 95, 107 and 110 are received under `--firmware-appendix-cc`, and the value law of all received numbers is measured.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Appendix controllers missing or partial.
