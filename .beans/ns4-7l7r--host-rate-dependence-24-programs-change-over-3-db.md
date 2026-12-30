---
# ns4-7l7r
title: 'Host-rate dependence: 24 programs change over 3 dB or 500 Hz at 96 kHz'
status: in-progress
type: task
priority: high
created_at: 2026-12-18T22:05:12Z
updated_at: 2026-12-29T01:00:00Z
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

2026-12-26 (D1731): the opt-in `--synth-ladder-oversample` brings the last 44.1 kHz program inside (ScissorSplit Whl -1.20 dB); it stays off because the response stepped at the threshold. The 44.1 kHz re-run covered the 165 programs with a synth part; only synth filter code changed.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1995. ScissorSplit Whl at 44.1 kHz stays over 3 dB by default; #1995 does not close that box.

2026-12-28/29 (pull request 1995): the threshold step is replaced by one ladder whose sample is split into two unequal sub-steps over `(0.45..0.49) fs` (`synth/fw_ladder_os.rs`, test `sweeping_the_cutoff_through_the_band_has_no_step`). Still opt-in: the D22 guard and the factory bank re-census need the local bank, and a resonance rise remains inside the band ([synth-engine](../docs/specs/synth-engine.md) 4.1).

2026-12-30 (pull request 1995): the split stopped self oscillation inside the band at resonance 0.7 and 0.75; both sub-steps now scale `kf` there (`FW_LADDER_OS_KF_BOOST`, EMPIRICAL; test `the_band_keeps_the_self_oscillation_of_a_resonant_ladder`).
