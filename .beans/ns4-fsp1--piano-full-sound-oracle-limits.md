---
# ns4-fsp1
title: 'Piano: the LLE cannot yet judge release or level-dependent effects'
status: in-progress
type: task
priority: normal
created_at: 2026-12-22T12:00:00Z
updated_at: 2026-12-24T14:30:00Z
parent: ns4-lle1
---

## Context
[native-vs-lle-full-sound](../docs/research/native-vs-lle-full-sound.md) (2026-12-22): 79 piano-only programs compare. With effects off the colour median is 2.4 dB, inside the 4 dB limit, but 23 programs are over the 3 dB level limit (French Harpsi -9.6, Amped Phase Clav -9.1) and 12 over the colour limit (Live CP Grand 9.0, Unstable CP 7.9). Whether the oracle tap or the native piano causes those is not known. What the oracle cannot judge:

| Limit | Evidence |
|---|---|
| Release | the LLE level rises after note off (`Felt Upright`, -28 to -22 dBFS), so tail gaps and the pedals are not comparable |
| Tap | `--smp-bus-tap` is a unity stand-in; wah, compressor and amp see the wrong level (8 of the 10 `effects` programs) |
| Firmware routing | piano reaches the host with peak 0 |

## Higher Goal
A piano oracle good enough to measure tail, pedals and effect drive.

## Acceptance Criteria
- [x] A piano run decays after note off (69 programs, [lle-piano-release-recheck](docs/research/lle-piano-release-recheck.md); the level first rises where the key-up sample starts)
- [ ] The piano signal reaches the host through the post stage the images use
- [ ] The census piano rows are rerun

## Out of Scope
Native piano engine changes without that evidence.

## Summary of Changes
2026-12-24: rechecked the release with `tools/lle_piano_release.py`. The post stage and the census rerun stay open.
