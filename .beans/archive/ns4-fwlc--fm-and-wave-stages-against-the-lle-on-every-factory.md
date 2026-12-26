---
# ns4-fwlc
title: FM and WAVE stages against the LLE on every factory layer
status: completed
type: task
created_at: 2026-12-23T08:30:00Z
updated_at: 2026-12-23T08:30:00Z
---

## Context

The feature census lists the FM placeholder (opt-in `--synth-fw-fm`), Unison ignored on FM and the
synthetic WAVE bank. #1259 fixed the FM level and the WAVE table ids.

## Higher Goal

Native core matches the firmware, with the LLE as oracle.

## Acceptance Criteria

- [x] Stage-level comparison of every factory FM and WAVE layer, with numbers
- [x] Port fixed where it differs (WAVE rate and stereo, FM Unison and depth)
- [x] Specs and decisions

## Out of Scope

Default flips, the oscillator envelope model, note-on operator phases.

## Summary of Changes

`docs/research/fm-wave-lle-compare.md`, D1313, D1313a, `tools/synth_voice_compare.py`.

Follow-up (D1384, WP8 a): the FM wave selector now reaches the firmware voice and Store keeps bank, group and wave.

Follow-up (D1395, WP8 b): the DSP's note-on operator phases are ported, opt-in (`--synth-fm-phases`).
