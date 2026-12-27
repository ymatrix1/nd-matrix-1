---
# ns4-m2rq
title: 'Piano: the default key-up still rises after a long hold'
status: todo
type: bug
priority: normal
created_at: 2026-12-26T23:30:00Z
updated_at: 2026-12-26T23:30:00Z
---

## Context
Left over from issue 1721. The default key-up is `0.30 * level` times the note's envelope (D1760). The sample's own decay is not in the envelope, so long holds still rise: median +9 dB after 8 s on 83 piano-only programs ([piano-keyup-release-swell](../docs/research/piano-keyup-release-swell.md) s3).

## Higher Goal
Releases that decay like the instrument's.

## Acceptance Criteria
- [ ] A recording or firmware trace says how the key-up level follows the held time
- [ ] Default release does not rise above the instrument's after a long hold

## Out of Scope
Tuning a level to one clip.
