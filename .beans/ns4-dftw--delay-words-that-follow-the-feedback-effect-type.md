---
# ns4-dftw
title: Delay words that follow the feedback effect type
status: completed
type: task
created_at: 2026-12-29T19:00:00Z
updated_at: 2026-12-29T19:00:00Z
---

## Context
`kDlyFbFxType` changes words of the delay itself; the port of the effect stages left them out.

## Higher Goal
The delay follows the firmware words for every feedback effect type.

## Acceptance Criteria
- [x] Words measured on synth, piano and organ units for all types and filter values
- [x] Opt-in port with tests and a committed ARM check
- [ ] Default (needs the D22 guard on the owner's PC)

## Out of Scope
Default flips; `--fx-reverb-sharc-bounds`.

## Summary of Changes
`FirmwareFx::delay_fb_type_words` (`--fx-delay-fb-type-words`), `tools/fx_delay_fb_type_words.py`, docs/research/fx-delay-fb-type-words.md.
