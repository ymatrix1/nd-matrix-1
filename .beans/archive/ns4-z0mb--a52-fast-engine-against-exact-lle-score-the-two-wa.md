---
# ns4-z0mb
title: 'A:52 fast engine against exact LLE: score the two WAVs'
status: completed
type: task
priority: normal
created_at: 2026-11-29T06:04:00Z
updated_at: 2026-12-26T12:00:00Z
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

- [x] Exact A:52 render with non-zero output for the played notes (with the `--smp-gates` stand-in)
- [x] `tools/wav_stats.py` and `audio_compare` numbers (level, envelope, centroid, bands, shape error) in section 5 of the note
- [x] Differences named and tagged (EMPIRICAL / ASSUMED), with the resampling 43.4 kHz to 48 kHz stated

## Out of Scope

- Fixing the differences.

## Summary of Changes

Recorded the matched full-run attempt in section 5 of `docs/research/a52-end-to-end.md`: the exact WAV is all zeros, so `audio_compare` returns `silence_gap` and floor artifacts, no fidelity score. The bean stays in progress until an exact render has audio for the played notes.

## 2026-12-23
With the SMP gate words written the first note is audible (`a52-library-bind` s6), only the first note, so criterion 1 is still not met.

2026-12-26 sweep: left: an exact A:52 render with every played note and both piano layers, and its `audio_compare` numbers; blocker ns4-a701 is still open.

2026-12-26 (later): done in [a52-end-to-end](../../docs/research/a52-end-to-end.md) s5.1 with the gate stand-in. Piano layer B is disabled in this program. The real gate path stays with ns4-a701.
