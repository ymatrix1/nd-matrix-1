---
# ns4-7l7r
title: 'Host-rate dependence: 24 programs change over 3 dB or 500 Hz at 96 kHz'
status: in-progress
type: task
priority: high
created_at: 2026-12-18T22:05:12Z
updated_at: 2026-12-26T12:00:00Z
parent: ns4-4qrk
---

**Context**: firmware-parity-audit s5: at 96 kHz 24 programs (145 over 1 dB or 250 Hz) differ from the 48 kHz render (J3 Soul Lead +10.7 dB, Dramatic Opening +9.2 dB, Classic Wah Clav -7.4 dB); 1 at 44.1 kHz. 13 clear with --legacy-fx-ports, 8 more with --legacy-all, 3 stay. OQ61.

**Higher Goal**: output independent of the host rate (the hardware has one rate); no hardware clip needed.

**Acceptance Criteria**
- [x] Per-program bisect (default flag, FX port) for the 24 programs, table in docs/research/host-rate-census.md
- [x] Stages whose recurrence follows the host rate fixed: the whole FX chain runs at 48 kHz behind `CanonRate` (D329); 48 kHz bit-identical
- [ ] fw_parity_sweep --rates 44100,96000 shows no program over 3 dB or 500 Hz: 96 kHz 0 (D1600), 44.1 kHz 1 by default (F ScissorSplit Whl), 0 with `--synth-ladder-oversample` (D1731)
- [x] Re-run after PR 948 merges ([host-rate-census](../docs/research/host-rate-census.md) s6)
- [x] Follow-up: Danceflr Peak MW synth strip (no longer over on current main)

**Out of Scope**: changing a default for tone reasons (D22).

## Summary of Changes

`fx/canon_rate.rs` (`CanonRate`), `LayerFxChain::new` / `new_native`, D329, spec `effects-and-routing.md`, [host-rate-census](../docs/research/host-rate-census.md). Unit tests: `fx/tests_canon_rate.rs` (EQ, delay and reverb, tremolo rate at 44.1, 48 and 96 kHz, with a negative control that sees the old defect) and `fx/canon_rate.rs` (flat to 16 kHz within 0.05 dB, per-frame one-pole equal at every host rate, latency).

2026-12-23: #948 (D337) is merged and D363 made the exact Ladder24 pole the default, but no re-run of the rate sweep is recorded in [host-rate-census](../docs/research/host-rate-census.md). Remaining: that re-run and the Danceflr Peak MW follow-up.

2026-12-26 sweep: left: the `fw_parity_sweep --rates 44100,96000` re-run after the Ladder24 changes (needs the local factory bank; no result recorded) and the Danceflr Peak MW synth strip follow-up.

2026-12-26 (D1600, PR 1600): re-census done. Noise, SUPER 2..4 and the Ladder24 (DC blocker, lowest pole, cutoff ceiling) no longer follow the host rate; 48 kHz unchanged. Open: ScissorSplit Whl at 44.1 kHz (would need an oversampled Ladder24 on hosts under 48 kHz).

2026-12-26 (D1731): the opt-in `--synth-ladder-oversample` brings the last 44.1 kHz program inside (ScissorSplit Whl -1.20 dB); it stays off because the response steps at the threshold. The 44.1 kHz re-run covered the 165 programs with a synth part; only synth filter code changed.

2026-12-28: added a continuous linear crossfade over `(0.45..0.49) fs` (`FW_LADDER_OS_FADE_WIDTH = 0.04`) between the single-step host-rate `FwLadder` and the double-step `FwLadder` inside `FwFilter` / `FwCoefs` (`--synth-ladder-oversample`), eliminating the 4.7-7.1 dB threshold step across 21,600..21,620 Hz on a 44.1 kHz host (tests: `oversampled_open_ladder_crossfade_has_no_step_at_threshold`, `ladder_layer_stays_within_3db_and_500hz_across_host_rates`). Kept opt-in pending D22 guard measurement on the local factory bank (`.reference/` absent in this worktree).
