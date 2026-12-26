---
# ns4-dp50
title: 'Turn on by default the ported switches that have a firmware check'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
The owner allowed default flips of already ported behaviour (2026-12-22), limited to what is validated against the firmware or the LLE. Earlier batches: D1152 and D1158.

## Higher Goal
The native core matches the firmware without extra flags.

## Acceptance Criteria
- [x] Every candidate switch checked against its decision record; flipped or left off with a reason (D1314).
- [x] Each flipped switch has a `--legacy-*` opt-out covered by `--legacy-all`, with tests.
- [x] `render_hash` and the 384-program sweep reported before and after.
- [x] Specs, roadmap and decision record updated.

## Out of Scope
The 17-clip `synth_validate.py` mean (needs the owner's hardware clips). `piano_slew` and the piano chain (the owner preferred the default by ear). The SHARC+ reverb bounds (on hold while the reverb capture is investigated). Switches with an ASSUMED or EMPIRICAL part (listed in D1314b).

## Summary of Changes
Nine switches are on by default: Mod 1 / Mod 2 call rate, delay feedback filter rate, synth Amp EQ routine, synth glide law, arp accent law, fixed Osc Ctrl on WAVE and PURE pulses, Vox key queue, synth sustain pedal, compressor Fast words. The third batch (D1314a, pull request 1284) is carried along with the fixes from its review. The reverb pointer words landed separately (D1330). A second set (D1314b) adds the organ and piano octave limits, the `Pipe2` wave, the piano stream edges, the firmware Osc Ctrl law and its velocity factor, the mono return order, the sample tail filter, the compressor second detector, the Flanger / Vibe variation words and Mod 1 under the Master Clock. See D1314 and D1314b for the evidence and the lists left off.
