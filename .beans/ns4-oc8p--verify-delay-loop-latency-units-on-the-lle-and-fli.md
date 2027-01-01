---
# ns4-oc8p
title: Verify delay_loop_latency_units on the LLE and flip default
status: completed
type: task
created_at: 2026-12-29T19:54:19Z
updated_at: 2026-12-29T19:54:19Z
parent: ns4-4qrk
---

## Context
D1522 kept --fx-delay-loop-latency-units off by default until checked against the full LLE.

## Higher Goal
Match the hardware delay loop cadence on synth and organ units by default.

## Acceptance Criteria
- [x] Committed reproducible LLE check for organ (0x1208D9) and synth (0x1208AF)
- [x] Legacy opt-out --legacy-delay-loop-latency-units covered by --legacy-fx-ports and --legacy-all
- [x] Default flipped to on with before/after 17-clip guard numbers recorded
- [x] Specs, research notes, and decision file updated

## Out of Scope
Piano unit (already default since D1467), hardware recordings.

## Summary of Changes
Added tools/lle_delay_loop_lag.py and its test, flipped delay_loop_latency_units on in FirmwareFx::ALL and render_opts_batch2.rs, updated tests_wired_words_default.rs and docs, and fixed the pre-existing ENGINE array length mismatch in render_opts_verified.rs.
