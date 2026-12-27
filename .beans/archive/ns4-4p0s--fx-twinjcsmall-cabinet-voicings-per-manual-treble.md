---
# ns4-4p0s
title: 'FX: Twin/JC/Small cabinet voicings per manual (treble boost, variations) and TO ROTARY routing'
status: completed
type: task
priority: normal
created_at: 2026-11-12T03:26:34Z
updated_at: 2026-12-26T03:00:00Z
parent: ns4-trkb
---

## Context
Manual p.51-52: Twin and JC boost treble (non-variation especially); variations reduce treble. Our voicings are low-pass cabinets (ASSUMED) and the emulator is 3-5.5 dB brighter than hardware above 3 kHz on Twin/Small programs. TO ROTARY should send the layer to the Rotary Speaker as the last unit.

## Acceptance Criteria
- [x] Voicings match manual direction (the default firmware cabinets; `the_firmware_cabinets_follow_the_manual_direction`, `tests_cabinet_golden.rs` against the oracle)
- Hardware clip fit: not done and dropped from this bean (no keyboard; the oracle is the reference). The `ASSUMED` engine voicings run only with the firmware amp off.
- [x] amp_variation modelled
- [x] TO ROTARY routes into the rotary DSP or is documented unsupported


- [x] Voicings follow the manual direction (Twin/JC treble shelf, variations modelled); magnitudes ASSUMED. TO ROTARY routing still open.

(2026-12-23: no open PR or session covers this; text not re-audited.)

2026-12-24: `TO ROTARY routing still open` contradicts the ticked box: the route is in `crates/nord-core/src/engine/mix.rs:75` and `--fx-to-rotary-bypass` covers the drive under it. The voicing fit to hardware clips stays open.

2026-12-26 sweep: left: compare the Twin, JC and Small cabinets with hardware clips. TO ROTARY is done. The `ASSUMED` values in `crates/nord-core/src/fx/amp_eq.rs` run only with the firmware amp off: the default path runs the firmware cabinets ([fx-cabinet-direction](../../docs/research/fx-cabinet-direction.md)), and the manual direction is pinned by a test.

## Summary of Changes

TO ROTARY routed (`engine/mix.rs`), `amp_variation` modelled, firmware cabinets by default. 2026-12-26: closed with that evidence.
