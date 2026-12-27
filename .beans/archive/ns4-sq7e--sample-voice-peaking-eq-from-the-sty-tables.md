---
# ns4-sq7e
title: 'Sample voice: port the per-voice peaking EQ of the sty tables'
status: completed
type: task
priority: low
created_at: 2026-12-26T19:00:00Z
updated_at: 2026-12-27T03:30:00Z
parent: ns4-trkb
---

**Context**: PNO core 2 runs one peaking EQ band per sample voice ([fx-swept-bank-eq](../docs/research/fx-swept-bank-eq.md), D1711a). The engine does not model it.

**Higher Goal**: sample playback matches the firmware.

**Acceptance Criteria**
- [x] Trace the enable bit (`DM(8, I4)` bit 3) and the dry gain (`DM(9, I4)`)
- [x] Join `\0sty` bytes to the ARM object fields by running the parser
- [x] Port the band into the sample voice, tested against `tools/sample_eq_lle.py`

**Out of Scope**: Amp EQ, FX chain.

## Summary of Changes

`synth/sample_eq/` plays the band per sample voice, on by default with an OS update file (`--sample-voice-eq off`). The bit is set in running voices, the dry gain is 1.0, the table index is `key + 4`. Coefficient words equal the running DSP's ([fx-swept-bank-eq](../../docs/research/fx-swept-bank-eq.md) s5). The band's audio was not compared (PNO core 2 is silent for a sample voice in the harness).

