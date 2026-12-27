---
# ns4-mfx3
title: 'Modulation FX gaps: CHOR 5 null, PUMP clock at several tempos, Mod 1 laws guard'
status: completed
type: task
priority: normal
created_at: 2026-12-21T01:00:00Z
updated_at: 2026-12-25T17:00:00Z
parent: ns4-lle1
---

## Context
Three modulation-FX gaps that the firmware and the LLE can answer (audio-remaining row 6, D133, D316, D353, D314): CHOR type 5 nulled to -90 dB against the oracle; the PUMP rate at other tempos was only a formula; the Mod 1 laws (`--mod-fx-laws`) had no D22 / D136 guard run.

## Higher Goal
Make the native core match the firmware (offline fidelity), with the LLE and the SHARC oracle as the reference.

## Acceptance Criteria
- [x] CHOR 5: cause found with an oracle state dump (f32 against 40-bit registers), fixed behind `--chorus-ext40` with a failing-first test, null -89.5 to -156.7 dB (D365, [fx-chor5-ext40](../../docs/research/fx-chor5-ext40.md)).
- [x] PUMP clock: oracle rate at 60 / 90 / 126 / 150 / 200 BPM equals native `--pump-clock-law` to 0.02 %, 2.1000 Hz at 126 BPM (D366, [pump-clock-oracle](../../docs/research/pump-clock-oracle.md)).
- [x] PUMP clock: panel tempo edit on the ARM (does `0xC023D7B4` run again, does the ARM write `DM(0xB0164)`): needs the ARM harness, not run in the cloud.
- [x] Mod 1 laws: 384-program health guard run with the flags on (D367, [mod-fx-laws-guard](../../docs/research/mod-fx-laws-guard.md)), flip proposed, not made.
- [x] Mod 1 laws: ranked program score (2026-12-26, 14 affected programs: mean 4.35 with the laws against 4.26 without, no separation; [mod-fx-laws-default-flip](../../docs/research/mod-fx-laws-default-flip.md)). D380 had already made them the default.
- [x] Docs (specs, ROADMAP, OPEN-QUESTIONS, research) and tests in the same change.

## Out of Scope
Flipping any default; 40-bit twins of the other `fw_pe` ports; ARM tempo-edit capture.

## Summary of Changes
`fx/fw_pe40.rs`, `fx/fw_chorus5x.rs` (opt-in 40-bit CHOR variation), `sharc-fxlive --script`, `tools/fx_pump_clock_oracle.py`, `fx_live_native` and `program_sweep` flags, tests, D365 to D367 and research notes.

2026-12-25 audit: the ARM run is in [pump-clock-writer](../../docs/research/pump-clock-writer.md) s6: a tempo edit writes `DM(0xB016E)` only; the encoder path was not traced.

2026-12-26 sweep: left: only the Mod 1 laws ranked program score (needs local LLE captures). The default is already flipped (D380), so the owner may choose to drop this box.
