---
# ns4-arpx
title: Trace arpeggio layers whose step notes differ from the ARM
status: todo
type: task
priority: normal
created_at: 2026-12-26T10:00:00Z
updated_at: 2026-12-26T10:00:00Z
---

## Context
Seven factory layers differ in step pitches from the ARM at every index shift ([causes](../docs/research/arm-native-event-diff-causes.md)). The harness clock phase may explain some.

## Higher Goal
Native arpeggios play the firmware's notes.

## Acceptance Criteria
- [ ] Each of the seven layers is assigned a cause (engine, harness phase, or first-key arrival)
- [ ] Engine causes get a test and an opt-in or a fix

## Out of Scope
Default flip of the step law (D1297).

## Summary of Changes
None yet.
