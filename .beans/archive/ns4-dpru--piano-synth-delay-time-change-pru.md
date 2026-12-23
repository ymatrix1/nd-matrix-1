---
# ns4-dpru
title: 'FX: decode and port the piano and synth delay time change (PRU0)'
status: completed
type: task
priority: normal
created_at: 2026-12-23T17:00:00Z
updated_at: 2026-12-23T17:00:00Z
---

## Context
The delay time method `0xC01FF70C` sends no DSP words for the piano and synth units.

## Higher Goal
The native delay does what the firmware does.

## Acceptance Criteria
- [x] Find where the time goes (PRU0 data RAM)
- [x] Execute the PRU program and measure fade and glide
- [x] Port into the opt-ins, default unchanged, tests
- [x] Count the factory programs

## Out of Scope
Default flips. The ARM's rate limit on time writes.

## Summary of Changes
`tools/pru_emu.py`, `tools/pru_delay.py`, `fw_delay_fade.rs`, `fw_delay_analog.rs`, [fx-delay-pru](../../docs/research/fx-delay-pru.md), D1359.
