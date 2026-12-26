---
# ns4-pfx1
title: 'Piano FX1 bus word in front of the insert effects'
status: completed
type: bug
priority: high
created_at: 2026-12-26T06:00:00Z
updated_at: 2026-12-26T06:00:00Z
parent: ns4-4qrk
---

## Context
The integration check of the defaults changed since 2026-12-24 found pianos with a compressor or amp 4 to 8 dB over the LLE after D1486 (one, Bounce Clav, 4 dB under).

## Higher Goal
The native core matches the firmware.

## Acceptance Criteria
- [x] The piano FX1 word reaches the insert effects
- [x] Test that fails without the change
- [x] LLE comparison on the programs that moved

## Out of Scope
The split of the word around the delay (1.14 before the inserts, 2.5 behind the delay), organ level.

## Summary of Changes
Opt-in `--piano-fx1-front` (D1621): `engine/block.rs` applies the word on the rack input, `engine/mix.rs` then does not apply it behind the rack. The default is unchanged.
