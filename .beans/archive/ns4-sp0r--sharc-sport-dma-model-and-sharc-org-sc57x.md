---
title: SHARC SPORT audio DMA model and sharc-org --sc57x
status: completed
updated_at: 2026-12-27T15:00:00Z
type: task
---

## Context
SPORT channels were register-only; D353 descriptors address both cores through the global map.

## Higher Goal
LLE and oracle move the audio words the firmware descriptors describe.

## Acceptance Criteria
- [x] Opt-in SPORT DMA (one unit per clock) with the global core memory view
- [x] Tests with the D353 transmit and receive descriptors
- [x] `sharc-org --sc57x CORE --sport-dma`
- [x] Chip to chip wire in the LLE engine, run on real images

## Out of Scope
Wire-clock pacing, DAI/SRU routing.

## Summary of Changes
`periph/sport.rs`, `Channel::pump_unit`, `Sc57x::sport_clock`, `Core` wrappers, `sharc-org` options, D364.

## 2026-12-23
The engine now moves audio between chips along the DMA descriptors (`nord_lle::fw_route`, opt-in `--fx-routing firmware`, D482, run on real images), by copying transmit halves at pass granularity. It does not use this SPORT DMA model (D364 follow-up), so the box stays open for that or for a decision that D482 replaces it.

2026-12-26 sweep: left: the chip to chip wire over the SPORT DMA model (only `sharc-org` calls `sc57x_sport_clock`), or an owner decision that D482 replaces it.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** Drive sc57x_sport_clock from the LLE engine for the chip to chip wire on real images and compare with the D482 pass copy. Full remainder: Chip to chip wire over the SPORT DMA model in the LLE, or an owner decision that D482 replaces it.

2026-12-27: `nord_lle::fw_route::wire` (opt-in `NS4_LLE_SPORT_WIRE=1`) drives the D364 model from the engine for the FX, PNO and ORG strips, run on v1.66 images: the pass copy's output, 4 frames later ([dsp-pass-phase](../docs/research/dsp-pass-phase.md) s6). The D482 copy stays the default. Not on the wire: FX to tone rings, DAC, the 21489 ports of SY and SMP (no model).

