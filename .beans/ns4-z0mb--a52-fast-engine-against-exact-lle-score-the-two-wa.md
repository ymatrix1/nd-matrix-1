---
# ns4-z0mb
title: 'A:52 fast engine against exact LLE: score the two WAVs'
status: in-progress
type: task
priority: normal
created_at: 2026-11-29T06:04:00Z
updated_at: 2026-11-29T08:23:17Z
parent: ns4-lle1
blocked_by:
    - ns4-gqyu
    - ns4-a701
---


## Context

The fast engine renders A:52 (`target/a52/fast.wav`, numbers in [a52-end-to-end](docs/research/a52-end-to-end.md) s5). The exact render of the same MIDI is silent until the SMP break is fixed, so there are no comparison numbers. `tools/wav_stats.py` and `audio_compare` exist.

## Higher Goal

Measured error between the fast engine and the exact LLE for one real program (Phase 8, ns4-lle1).

## Acceptance Criteria

- [x] Exact A:52 partial render with non-zero output for the first played note (full timeline and second layer still unresolved)
- [x] Run `tools/wav_stats.py` and `audio_compare`; record the exact silence and explain why level, envelope, centroid, bands, and shape-error scores are invalid in section 5 of the note
- [x] Name/tag the observed differences (EMPIRICAL / ASSUMED), with the resampling 43.4 kHz to 48 kHz stated

## Out of Scope

- Fixing the differences.

## Summary of Changes

Recorded a 108,000-tick exact A:52 run in section 8 of `docs/research/a52-end-to-end.md`. With a corrected EEPROM, post-setup bind, and diagnostic gate reopen, the first note reaches the host; later notes and piano B are still missing. Resampled and scored the partial render with `audio_compare` (FAIL; lag -722 frames, RMS difference -18.049 dB, mean absolute band difference 19.889 dB). These are not full-patch fidelity results.
