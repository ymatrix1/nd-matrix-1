---
# ns4-lvc1
title: 'Absolute level chain: where the native core and the LLE diverge between the voice and the host'
status: in-progress
type: task
priority: normal
created_at: 2026-12-21T00:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
The census puts the LLE synth lane 16.7 dB over the native render; FX1 gain is 0.1513 (-16.4 dB). Where does the gap live?

## Higher Goal
Make the native core match the firmware and hardware absolute levels, with the LLE as the oracle.

## Acceptance Criteria
- [x] Stage table core against LLE ([absolute-level-chain](../docs/research/absolute-level-chain.md))
- [x] Stage constants pinned by tests (`level_chain.rs`, `engine/tests_level_chain.rs`)
- [x] Opt-in flag only if a stage is proven: none proven in the core (FX1 is LLE only), none added
- [x] Confirm the FX1 gain per program and trace the 0.811 factor (ns4-fx1g, D475)
- [x] Piano FX1 words ported opt-in; piano and Vox checked against the LLE ([piano-organ-lle-balance](../docs/research/piano-organ-lle-balance.md))
- [x] B3 and Pipe operands found and ported opt-in ([organ-pipe-b3-chain](../docs/research/organ-pipe-b3-chain.md))
- [ ] Farfisa and the remaining organ residuals against the LLE lane
- [ ] Hardware synth, organ and piano clips at a known fader (OQ86)

## Out of Scope
Default audio changes (D22 / D136 guard and owner approval).

## Summary of Changes
New `crates/nord-core/src/level_chain.rs` (10 tests), `engine/tests_level_chain.rs` (2 tests), research note, D369, OQ24 and ROADMAP lines. No render change. 2026-12-23: the D49 25 dB piano / organ spread is budgeted stage by stage (`docs/research/level-spread-budget.md`): 18.9 dB on the same clips, per clip. 2026-12-23: `--firmware-piano-fx1` (default render unchanged), `tools/lle_piano_organ_balance.py`.

2026-12-26 sweep: left: Farfisa and other organ residuals against the LLE lane, and hardware clips at a known fader (OQ86).

2026-12-26 (D1676, [organ-w4-accuracy](../docs/research/organ-w4-accuracy.md)): Farfisa re-measured against the LLE, the opt-in stage is within 0.1 dB and 2.0 dB colour; B3 firmware scanner default with an OS update file (D1827). Left: key click (owner listening), LLE drawbar balance, hardware clips (OQ86).

2026-12-26 web recordings ([web-recordings-piano-fx](../docs/research/web-recordings-piano-fx.md)): no recording states a level with the master setting; the Stage 4 has no USB audio, so an absolute level needs a calibrated interface.

2026-12-26 forum recordings ([forum-threads-26947-26877-24461-24350-hardware](../docs/research/forum-threads-26947-26877-24461-24350-hardware.md) s3.4, s4): relative level only. Jesus layers agree within about 3 dB; in "I can't dance" the Wurlitzer is about 8 dB weaker against the synth in the core (candidate, velocity fitted). Organ against piano could not be measured. Left: unchanged.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. Hardware clips at a known fader (OQ86); organ residuals against the LLE.
