---
# ns4-arpm
title: 'Modern UI: Arpeggiator / Gate modes, menu values and clock divisions'
status: completed
type: task
priority: normal
created_at: 2026-12-27T17:00:00Z
updated_at: 2026-12-27T17:00:00Z
parent: ns4-ctrl
---

## Context
Manual audit, Arpeggiator / Gate and Master Clock rows: the Modern UI could only start the stored mode, pick 1 to 4 octaves and edit gates.

## Higher Goal
Every arpeggiator setting a program stores can be seen and edited.

## Acceptance Criteria
- [x] Mode, direction, zig zag, rate or clock division, range in thirds, Gate envelope, pattern on/off, length, accent, pan, KB Hold exclude
- [x] LFO clock division while synced
- [x] Plugin parameters and readback

## Out of Scope
GROUP buttons, the five-page menu as such, per-section Delay and Mod 1 clock rows.

## Summary of Changes
`bays/synth/arp_menu.rs`, `modern_ui/synth_arp.rs`, pattern edits in `arp_pattern.rs`, host parameter `syntht_arp_direction`.
