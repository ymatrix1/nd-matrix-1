---
# ns4-sfup
title: Follow-ups raised by finished sessions that had no bean
status: todo
type: task
priority: normal
created_at: 2026-12-27T18:30:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context

Child sessions of 2026-12-26 and 2026-12-27 ended with open items in their last report. A keyword search of the open beans found no match for the ones below.

## Higher Goal

Nothing a session raised is lost when the session is archived.

## Acceptance Criteria

Each item is checked against `main` first; it gets its own bean, a fix, or a reason to drop it.

- [ ] Compare SY engine samples with the native ones and rerun the census sample pass (PR 1870)
- [ ] Measure the B3 percussion harmonic difference against the firmware emulator (PR 1852)
- [ ] Analyse the unused Triple Pedal videos and forum threads (recording search session)
- [ ] Triple pedal: Panel Assigned edge case (pedal session)
- [ ] Stale OLED test path (PR 1855)
- [ ] Ctrl Pedal indicator fix left after PR 1427, and the OQ38 sweep rate (PR 1645)
- [ ] Trace why the A:29 kick keeps ringing (LLE synth session)
- [ ] Record in docs/research/sample-deemphasis.md: sample Unison explains most of the Stereo AnaStr II gap (5.0 to 3.2 dB with `--sample-pitch fw`); Dynamic Trumpet is already under the limit (PR 1317 session, measurement not committed, rerun before quoting)
- [ ] HighPass fundamental in a pluck attack still differs from the LLE with Drive off (PR 1899)
- [ ] NRPN gaps: vibrato type/enable/delay, piano and oscillator selection, effects, arp mode and direction (PRs 1856/1863; outside ns4-m1dv)
- [ ] Owner decisions to add to ns4-ownq: f32 reverb default (#1775), harpsichord shift default, controller profiles (#1877), Master Level, fw-cutoff and oracle rows, B3 one-block delay, sample fine tune default, #1511
- [ ] Check branch fix/b3-fw-fold-and-perc against merged #1883

## Out of Scope

Owner actions (signing secrets, listening decisions, manual DAW and MIDI checks).

## Summary of Changes

## Triage 2026-12-29

State at main `48c07c6b`: partial. No item ticked.
