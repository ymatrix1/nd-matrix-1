---
# ns4-k9wu
title: 'Piano: the key-up sample swells back at release (issue 1721)'
status: completed
type: bug
priority: high
created_at: 2026-12-26T21:00:00Z
updated_at: 2026-12-26T23:00:00Z
---

## Context
v0.1.18 plugin: a "wuup" at every piano key release. D1594 made the firmware key-up level default. It does not follow how far the note has faded, and recordings of the instrument do not jump (walkthrough-video-hardware-check, ep-classics-demos, web-recordings-piano-fx).

## Higher Goal
Releases that decay like the instrument's.

## Acceptance Criteria
- [x] Reproduced on factory pianos at v0.1.18 and main, cause shown
- [x] LLE compared at short and long holds
- [x] Key-up level opt-in again, with a regression test
- [x] Specs and decision updated

## Out of Scope
Finding what attenuates the key-up on the instrument.

## Summary of Changes

Cause: the firmware key-up level (default since D1594) plays at a fixed level and swells a faded note back. Opt-in again (D1760), test `by_default_the_key_up_stays_below_the_note`. No pitch or filter sweep. Evidence: `docs/research/piano-keyup-release-swell.md`.
