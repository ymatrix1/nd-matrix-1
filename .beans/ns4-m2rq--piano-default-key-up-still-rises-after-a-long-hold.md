---
# ns4-m2rq
title: 'Piano: the default key-up still rises after a long hold'
status: in-progress
type: bug
priority: normal
created_at: 2026-12-26T23:30:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
Left over from issue 1721. The default key-up is `0.30 * level` times the note's envelope (D1760). The sample's own decay is not in the envelope, so long holds still rise: median +9 dB after 8 s on 83 piano-only programs ([piano-keyup-release-swell](../docs/research/piano-keyup-release-swell.md) s3).

## Higher Goal
Releases that decay like the instrument's.

## Acceptance Criteria
- [x] A recording or firmware trace says how the key-up level follows the held time (piano-keyup-release-swell.md section 7)
- [x] The key-up law is found in the firmware (the search stays open) (D1912, #1912)
- [ ] Default release does not rise above the instrument's after a long hold

## Out of Scope
Tuning a level to one clip.

## Summary of Changes
2026-12-27 (D1847): the engine key-up is capped against the note's measured output. No firmware law found. Still open: programs above the recordings' range, mostly through effects, and the Pedal Noise level at a lift ([piano-keyup-release-swell](../docs/research/piano-keyup-release-swell.md) s6).

2026-12-27: the owner accepted D1847 as an ASSUMED default and asked for the law to be solved: "I accept, but we have to solve it and find it in the firmware." (translated from Portuguese). This bean stays open for that search.
2026-12-27 (D1912): the firmware law was found (the key-up reads the note's level from the SMP) and ported; it replaces the cap for sounds with a key-up record ([piano-keyup-release-swell](../docs/research/piano-keyup-release-swell.md) s7).

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. Dry long hold recording of the key up level.
