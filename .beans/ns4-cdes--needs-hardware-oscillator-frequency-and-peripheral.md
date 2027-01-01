---
# ns4-cdes
title: 'Needs hardware: oscillator frequency and peripheral timing (not measurable in CCES)'
status: todo
type: task
priority: deferred
created_at: 2026-11-29T05:42:55Z
updated_at: 2026-12-31T00:00:00Z
parent: ns4-4f1r
---

**Context**: The CCES 21571 simulator has no peripheral model (SEC, MDMA, SPI2, DMA, SPORT, CGU read as 0). The 22.222 MHz CLKIN (fCCLK = 18 x CLKIN, PLLM/PLLD/INDIV VERIFIED) and peripheral timing need a board or a recording. Parked so the CCES epic can close.

**Higher Goal**: promote ASSUMED model facts to VERIFIED with CCES before the trial ends.

**Acceptance Criteria**
- [ ] measure CLKIN/CCLK on a SY1SY2 or SMP chip, or find a recording that shows it
- [ ] peripheral timing assumptions listed in docs/research/sharc-chip-identity.md section 6 checked

**Out of Scope**: anything doable in CCES

**Summary of Changes**: (fill in on completion)

2026-12-26 sweep: left: no measurement or recording of CLKIN / CCLK (`CLKIN` stays `ASSUMED`, [audio-clock](../docs/research/audio-clock.md), OQ45) and no check of the peripheral timing assumptions. Needs a board or a recording.

2026-12-26 web hunt: only Stage 3 board photos were found, no crystal frequency readable ([synth-recordings-web-hunt](../docs/research/synth-recordings-web-hunt.md) s3.3). Left: both boxes.

2026-12-26: local board photos give no confident frequency reading; the low-confidence `24.00x` on `Y1` is in [more-recordings](../docs/research/more-recordings.md) ([pc-bean-items](../docs/research/pc-bean-items.md) s3). CLKIN stays `ASSUMED`.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: hardware.** CLKIN / CCLK measurement and peripheral timing checks need a board or recording.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. CLKIN, CCLK and peripheral timing.

2026-12-31: `U4` `ADSP-21571 KSWZ-4` and `U3` `ADSP-21489 KSWZ-4B` markings read; no frequency readable ([mainboard-photo-analysis](../docs/research/mainboard-photo-analysis.md)). A speed grade is not a measured clock. Both boxes stay open.
