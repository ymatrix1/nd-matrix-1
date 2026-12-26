---
# ns4-orcl
title: 'LLE: synth Amp Sim adds block-rate images, a full-wet delay returns no echo'
status: completed
type: task
priority: high
created_at: 2026-12-24T20:00:00Z
updated_at: 2026-12-26T06:00:00Z
parent: ns4-lle1
---

## Context
Two oracle faults found while explaining the worst census rows ([census-worst-programs-1224](../../docs/research/census-worst-programs-1224.md) s3, s4): an Amp Sim on a synth layer adds lines at multiples of `F / 16` around the note, and a delay at mix 127 mutes the dry path and returns no echo. EMPIRICAL.

## Higher Goal
The oracle is right about the FX, so the native core can be measured against it.

## Acceptance Criteria
- [x] The images are explained: the FX FIR0 model (`NS4_LLE_FX_FIR=1`) was not read by `lle_engine_run`
- [x] The rows flagged `synth_amp_model` are measured again (all 7, census-worst-programs-1224 s4)
- [x] The missing echo has a cause: PRU0, which moves the delay memory of piano and synth units, is not emulated (ASSUMED)
- [x] The PRU0 delay path is emulated behind an opt-in: a 20 ms full-wet delay returns its echo (synth units, firmware routing)
- [x] The three silent `delay_full_wet` programs are measured again (J3 Super Sawz; DistantGrand and RoomUpright Whl with the piano on the firmware routing, lle-pru-delay)

## Out of Scope
Native effects and their defaults.

2026-12-25 audit: Amp images fix is in open #1566; delay echo and census re-run open.
2026-12-26: #1566 and #1575 merged; the delay echo is in #1574.

## Summary of Changes

2026-12-26 audit against `main` @ `1d625845`: all five criteria are met. Amp Sim images: `lle_engine_run` uses the shared FX FIR0 (PR #1566). Delay echo: opt-in `NS4_LLE_PRU_DELAY=1` (`crates/nord-lle/src/pru/`, tests in `pru/tests.rs`, PR #1574), [lle-pru-delay](../../docs/research/lle-pru-delay.md). Re-measured rows: [census-worst-programs-1224](../../docs/research/census-worst-programs-1224.md) s3, s4.
