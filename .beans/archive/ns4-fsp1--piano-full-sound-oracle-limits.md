---
# ns4-fsp1
title: 'Piano: the LLE cannot yet judge release or level-dependent effects'
status: completed
type: task
priority: normal
created_at: 2026-12-22T12:00:00Z
updated_at: 2026-12-26T06:00:00Z
parent: ns4-lle1
---

## Context
[native-vs-lle-full-sound](../../docs/research/native-vs-lle-full-sound.md) (2026-12-22): 79 piano-only programs compare. With effects off the colour median is 2.4 dB, inside the 4 dB limit, but 23 programs are over the 3 dB level limit (French Harpsi -9.6, Amped Phase Clav -9.1) and 12 over the colour limit (Live CP Grand 9.0, Unstable CP 7.9). Whether the oracle tap or the native piano causes those is not known. What the oracle cannot judge:

| Limit | Evidence |
|---|---|
| Release | the LLE level rises after note off (`Felt Upright`, -28 to -22 dBFS), so tail gaps and the pedals are not comparable |
| Tap | `--smp-bus-tap` is a unity stand-in; wah, compressor and amp see the wrong level (8 of the 10 `effects` programs) |
| Firmware routing | piano reaches the host with peak 0 |

## Higher Goal
A piano oracle good enough to measure tail, pedals and effect drive.

## Acceptance Criteria
- [x] A piano run decays after note off (69 programs, [lle-piano-release-recheck](../../docs/research/lle-piano-release-recheck.md); the level first rises where the key-up sample starts)
- [x] The piano signal reaches the host through the post stage the images use (opt-in `--smp-gates` stand-in)
- [x] The census piano rows are rerun ([lle-mixed-program-piano](../../docs/research/lle-mixed-program-piano.md) s7)

## Out of Scope
Native piano engine changes without that evidence.

## Summary of Changes
2026-12-24: rechecked the release with `tools/lle_piano_release.py`. The post stage and the census rerun stay open.

2026-12-25: with the gates held open (`--piano-post-stage`) the release is comparable; the native default key-up is quieter than the LLE (`--piano-keyup-fw` closes most of it), and the Wah programs differ by 10 to 17 dB in colour with matching sources. The gate stand-in stays with `ns4-d83b`.

## Summary of Changes

2026-12-26 audit against `main` @ `1d625845`: all three criteria are met in code and data. `lle_engine_run --smp-gates` (`crates/nord-tools/src/bin/lle_engine_run/smp_gates.rs`), `tools/lle_full_census.py --piano-post-stage` (tests in `tools/tests/test_lle_full_census.py`), release recheck [lle-piano-release-recheck](../../docs/research/lle-piano-release-recheck.md), census rows [lle-mixed-program-piano](../../docs/research/lle-mixed-program-piano.md) s7 (PR #1582). Still open elsewhere: the gate stand-in (`ns4-d83b`), the Wah colour gap of 10 to 17 dB (lle-mixed-program-piano s7).
