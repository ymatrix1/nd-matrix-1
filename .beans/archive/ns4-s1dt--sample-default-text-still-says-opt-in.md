---
# ns4-s1dt
title: Sample pitch and loop text still says opt-in after D1769
status: completed
type: task
priority: normal
created_at: 2026-12-27T06:20:00Z
updated_at: 2026-12-27T06:20:00Z
---

## Context
A post-merge review of pull request 1769 found text on `main` that still calls the firmware sample loop and sample pitch opt-in, after D1769 turned both on.

## Higher Goal
Docs, decisions and code comments agree with the defaults.

## Acceptance Criteria
- [x] Module comment of `synth/sample_loop.rs`, research note `synth-sample-loop-words` and the four spec paragraphs name the current default
- [x] D1556 is marked superseded by D1769 for the default

## Out of Scope
Engine behaviour.

## Summary of Changes
Text only.
