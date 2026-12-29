---
# ns4-i198
title: 'Piano: loose ends found beside issue 1977'
status: todo
type: task
priority: low
created_at: 2026-12-28T00:00:00Z
updated_at: 2026-12-28T00:00:00Z
---

## Context

Search for the defect of issue 1977 elsewhere (a behaviour the engine gets wrong or a switch that does nothing).

## Higher Goal

No silent switch and no key damped that the firmware leaves ringing.

## Acceptance Criteria

- [ ] String Res changes the default sound (`ns4-pdnr`: the firmware voices are opt-in). On against off is 91 to 95 dB under the signal on five factory pianos; Soft Release, Pedal Noise, Unison, Dyn Comp and Timbre are 10 to 32 dB under
- [ ] Re-strike of a key without a damper with the pedal up: the engine soft-releases the earlier note (`piano/pedal_restrike.rs`; with the damper pedal down it keeps it, D282). What the firmware does is not established: a second note-on in the ARM harness started no voice, and in the LLE the re-strike differs from a fresh strike, so the difference of the two renders says nothing
- [ ] The default modal resonators count only keys that are down, not the top notes still ringing

## Out of Scope

Organ and synth switches (not searched).

## Summary of Changes
