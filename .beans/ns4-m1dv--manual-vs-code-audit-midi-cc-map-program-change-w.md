---
# ns4-m1dv
title: 'Manual-vs-code audit: MIDI CC map, Program Change wiring, Extern, pedals'
status: in-progress
type: task
priority: normal
created_at: 2026-12-19T12:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
A manual-vs-code audit found MIDI, Menus and Program divergences from the Nord Stage 4 manual (OS v1.6x p.13-14, p.40-44, p.54-57, p.60-64, Appendix II p.68-70). The PDF is not available in the cloud session, so the manual quotes in the task and `docs/specs/midi-and-control.md` are the evidence.

## Higher Goal
The emulator answers the same MIDI controllers, Program Changes and pedal functions as the hardware.

## Acceptance Criteria
- [x] 1. Incoming CC map follows Appendix II (CC59 / 60 filter, CC108 rotary, CC85 Mod 1 Amount, CC8 Layer Scene, CC82 / CC115 focus numbers, CC117 compressor `ASSUMED`); spec section 3 tagged; Bank LSB range corrected
- [x] 2. CC7 Volume received and classed as a Dev CC
- [x] 3. Extern Bank Select MSB / LSB have an Off state (default Off)
- [x] 4. Program Change in (standalone and plugin) and out wired through the `HostRequests` mailbox
- [x] 5. Extern Send On Load on program load; Program Up / Down consumed by the host; SW A runs all ten choices
- [x] 6. PANIC releases Extern notes and the keyboard out notes
- [x] 6b. Synth arpeggiator drives Extern output (D1573)
- [x] 7. TP-1 lists no longer offer Control
- [x] 8. Program Transpose decoded from `.ns4p` (bits 30..34, ARM recall; apply is opt-in, docs/research/program-transpose.md)
- [ ] 9. Preset browser Cancel revert and Store audition (OQ66)
- [ ] 10. Live Mode initial copies, instant store and Modern UI LIVE chips (OQ66)
- [ ] 11. Master Clock KBS, external MIDI clock, tempo range alignment (OQ65): KBS Soft landed (`engine/clock_sync.rs`) and the external clock (D1573); KBS Off / On and the range need hardware

## Out of Scope
Split / routing, Synth / FX work and the Modern UI layer focus (other sessions). NRPN parameter map.

## Summary of Changes
`crates/nord-core/src/midi.rs`, `engine/{midi_dispatch,midi_menu,extern_out,midi_out,program,program_ops,pedals,host_requests,telemetry_cell}.rs`, `nord-gui` audio / library / Program bay, `nord-panel/src/menus/{pedal,extern_menu}.rs`, `nord-plugin/src/lib.rs`, `docs/specs/midi-and-control.md`, `docs/OPEN-QUESTIONS.md`.

2026-12-25: re-checked against the code. Left: 9 and 10 (the Program bay logic draws no UI since D1207; the Modern UI needs its own screens, after #1427) and the hardware questions of 11.

2026-12-26 sweep: left: items 9 and 10 (Modern UI has no Cancel revert, Store audition or Live Mode; it says Live Mode is not available, OQ66) and 11 (KBS Off / On and tempo range need hardware, OQ65).

2026-12-26 (W20): 9 and 10 not done. Open PR #1427 changes `modern_ui/mod.rs` (the LIVE chip) and `state.rs`, so they were left alone. 9 also needs an answer to OQ66 (does Cancel restore the sound banks) and the plugin has no engine snapshot.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** Wire the Modern UI LIVE chip and eight slots to the existing LiveSlots model per manual p.13 and p.44 (item 10). Full remainder: Items 9 and 10 (Modern UI Cancel/Store audition and Live Mode) and the hardware parts of 11. Correction: 'Open PR #1427 changes modern_ui' is false: #1427 was closed unmerged on 2026-12-26.

## Triage 2026-12-29

State at main `48c07c6b`: partial. LIVE chip (OQ66), KBS Off/On and tempo range (OQ65).
