---
# ns4-tmrf
title: 'Reverb multi-tap: firmware pointer words (opt-in)'
status: scrapped
type: task
created_at: 2026-12-23T04:02:42Z
updated_at: 2026-12-25T17:00:00Z
---

## Context
18 list pointer words per type were captured with the reverb line length 0, so they step outside the delay line.

## Higher Goal
Native reverb types 2..11 run what the firmware sends.

## Acceptance Criteria
- [x] Words equal a full firmware boot (types 2, 7, 10)
- [x] Port equals the oracle on them, behind --fx-reverb-ring-words
- [ ] Listening verdict / hardware clip before a default flip

## Out of Scope
Default audio.

## Summary of Changes
Probe defaults are the installed field values; opt-in switch; research note.

2026-12-25 audit: superseded by D1330: the owner made the ring words the default. No hardware tail was recorded; D1330 keeps that open.
