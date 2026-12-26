---
# ns4-vnp2
title: Decode ORG DSP receive path and inject ARM messages in sharc-org
status: scrapped
type: task
created_at: 2026-11-12T21:41:39Z
updated_at: 2026-12-26T03:00:00Z
parent: ns4-trkb
---

## Context
sharc-org runs the ORG passes but no ARM data reaches the DSP.

## Higher Goal
Organ audio from the real ORG DSP code for 1:1 comparison.

## Acceptance Criteria
- [x] docs/research/dsp-rx-protocol.md with tagged findings
- [x] sharc-org --msg / --msg-script / --msg-base / --rx-irq with tests
- [x] ARM sender cross-check
- [ ] Audio produced (still blocked, see doc section 6)

## Out of Scope
core/float*.rs, multiplier.rs, alu.rs, sharc_run.rs.

## Summary of Changes
See PR.

## 2026-12-23
The premise is stale: the ORG images are synth voice cores 2 and 3 and they produce audio in the LLE engine ([lle-fx-routing](../../docs/research/lle-fx-routing.md) s3); organ audio comes from PNO core 1 and 2. Audio from the `sharc-org` harness with injected messages is still not shown. Candidate to scrap (owner decision).

## Reasons for Scrapping
The goal (organ audio from the real ORG DSP code) rests on a false premise. The ORG images are synth voice cores 2 and 3, and organ audio comes from PNO core 1 (Pipe) and PNO core 2 (B3, Vox, Farfisa): [lle-fx-routing](../../docs/research/lle-fx-routing.md) s3, D1106. The LLE engine already runs the ORG voices with audio, and `sharc-pass` gives organ chord audio from PNO core 1 ([pno-full-pass](../../docs/research/pno-full-pass.md)). The first three criteria were delivered ([dsp-rx-protocol](../../docs/research/dsp-rx-protocol.md), `sharc-org --msg`); only audio from the `sharc-org` harness stays unmade, and it would not be organ audio.
