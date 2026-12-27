---
# ns4-env1
title: 'Synth: amp and filter envelope edits do nothing after a program load'
status: completed
type: bug
priority: high
created_at: 2026-12-27T13:00:00Z
updated_at: 2026-12-27T13:00:00Z
---

## Context
A loaded program plays its stored envelope knobs (`strip_knobs`, knob laws on by default). Panel, host parameter and GROUP edits write only the time fields, so the Modern UI Amp A / D / R knobs, `synth_attack` / `synth_decay` / `synth_release` and the filter group copy had no effect on any loaded program (289 of 384 factory programs sound a synth layer). Test: an edited layer rendered bit for bit like the stored one.

## Higher Goal
Every envelope edit is heard.

## Acceptance Criteria
- [x] A time edited after a load changes the sound (`synth/env_edit.rs` tests)
- [x] Unedited programs render as before (`render_hash` identical to `main`)
- [x] Spec and decision

## Out of Scope
Controls the Modern UI lacks (ns4-ctrl). Filter cutoff and resonance, which already follow edits.

## Summary of Changes
An edited time moves the knob a Store would write for it.
