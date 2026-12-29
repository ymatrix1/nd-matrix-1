---
# ns4-fg20
title: 'Delay defaults: line, Analog, FLAM and ping pong are engine approximations'
status: completed
type: task
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-27T04:00:00Z
---

## Context
[Census](../../docs/research/feature-gap-census.md): line 155 programs, Analog 49, ping pong 17, FLAM 11.

## Higher Goal
Delays match the firmware.

## Acceptance Criteria
- [x] `delay_line`, `delay_analog_fw`, `delay_fb_flam`, `delay_ping_pong_analog` compared and decided

## Out of Scope
Delay time morph.

## Summary of Changes
Decided on 2026-12-28 (pull request 1993, D1993, [fx-delay-switch-compare](../../docs/research/fx-delay-switch-compare.md)):

| Switch | Decision | Reason |
|---|---|---|
| `delay_fb_flam` | default on (`--legacy-delay-fb-flam`) | width gap to the LLE 10.9 to 2.3 dB; no guard program changes |
| `delay_line` | stays opt-in | gaps to the LLE move both ways; 5 guard programs change and could not be scored |
| `delay_analog_fw` | stays opt-in | no level or colour gap moves by more than 0.7 dB |
| `delay_ping_pong_analog` | stays opt-in | 1 program; engine drive placement ASSUMED, organ matrix not captured |
