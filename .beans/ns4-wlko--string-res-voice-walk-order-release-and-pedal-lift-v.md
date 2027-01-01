---
# ns4-wlko
title: 'String Res: voice walk order, release and pedal lift against the LLE'
status: todo
type: task
priority: high
created_at: 2026-12-29T20:00:00Z
updated_at: 2026-12-29T20:00:00Z
---

## Context
`tools/lle_piano_resonance_compare.py` shows the opt-in String Res voices match the LLE for one held key only (`docs/research/piano-resonance-voices.md` s11, D2034). Issue 1977 stays open for the default.

## Higher Goal
String Res is audible by default and follows the firmware.

## Acceptance Criteria
- [~] Port the voice order of `0xC003DDC0` and the stop rule (`walk_order.rs` ported with SHARC `smp_log_byte` and 72-tick `WalkCache` under `#[cfg(test)]`; production wiring disabled until the 114-slot voice ring and `DM 0x9268E` gain writer are ported so `release-one-of-two` does not regress).
- [~] Trace why releasing the struck key ends its resonance signal in the LLE (`off:72` makes no resonance gain write; C5 cancels leaving `1577.5 Hz` decaying `-31.7 -> -44.3 dB`).
- [~] Trace the signal at a lift after both keys were let go (fixed ramp-down in `release.rs`: `-137.8` dB / `spec 0.08` -> `-27.9` dB / `spec 0.95` on White Grand; `0x004ebb1b` start gain remains open).
- [ ] Every row of the comparison agrees; then make the voices the default with a legacy opt-out.

## Out of Scope
The invented modal resonators.

## 2027-01-01

Rerun on White Grand: no change against s12. New check `tools/arm_piano_resonance_damp.py`: voice reuse also cuts resonance voices at releases. Nothing ported; the next step is still the firmware's voice allocator (114 slots, level cache, steal order). `docs/research/piano-resonance-voices.md` s13.

