---
# ns4-zf7l
title: 'Piano held-note loop (issue #640): loop region, decay and review follow-ups'
status: in-progress
type: task
created_at: 2026-11-27T23:10:42Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-trkb
---

## Context
Issue #640: a held `.npno` note ended abruptly at the stroke end. D243 faded the tail (owner choice over a loop); PR #675 (D250, renumbered D255) found that the firmware SMP loops the stroke's loop region and decays it by `F+6`, and implemented it. The #675 review left follow-ups.

## Higher Goal
Held piano notes behave like the hardware (loop, decay, no cut) on every path (default, `--piano-slew-fw`, SFZ), with honest provenance tags.

## Acceptance Criteria
- [x] `.npno` strokes loop and decay in the loop region, freed below `1e-4` (PR #675, `piano/sample_loop.rs`)
- [x] SFZ regions loop only for `loop_mode=loop_continuous|loop_sustain`, `loop_end` inclusive, with tests from SFZ text to the voice (`piano/sfz.rs`, `piano/loop_tests.rs`)
- [x] The vacuous `late > 0.0` assertion is replaced by a freed-voice assertion; no decay before the loop start and the in-loop slope are pinned (`piano/loop_tests.rs`)
- [x] `--piano-slew-fw` looped voices take `F+6` in the loop and are stolen by their slew gain (`SlewVoice::set_rate`, `steal_level`)
- [x] D255 and docs reworded ("loop region", `VERIFIED` only for strokes 513 and 502, survey `EMPIRICAL` with method); the SFZ and slew rules are in `specs/piano-engine.md` s9a
- [x] SFZ parser and loop tests moved out of `piano.rs` (behaviour-preserving commits); remaining size in TD-09
- [x] Level at loop entry, `F+7` hold decay and loop seam checked against the LLE in place of a recording (no keyboard); the default now applies `F+7` (D1726)
- [ ] Owner confirms the reversal of D243 (D255 status note)
- [ ] Hardware recording of a 10 s held note (OQ20; not possible without a keyboard)

## Out of Scope
Predictor history after the wrap, `one_shot` ignoring the key-up, file-embedded SFZ loop points, splitting the rest of `piano.rs` and `cbin/piano_sample.rs` (TD-09).

## Summary of Changes
2026-11-27: follow-ups of the #675 review in one PR (SFZ `loop_mode`, test fixes, slew rate switch and steal priority, docs and tags, D250 renumbered to D255 because D250 was taken twice on `main`).

2026-12-26 sweep: left: owner confirmation of the D243 reversal (D255 still says pending; issue #640 being closed does not record it) and the 10 s hardware recording (OQ20).

2026-12-26 web recordings ([web-recordings-piano-fx](../docs/research/web-recordings-piano-fx.md) s2): two piano library demos hold a note 7.0 s (Pearl Upright F1) and 9.75 s (Silver Grand chord) past the stroke end, so the loop exists on hardware; core, LLE and recording agree within 1 dB on F1. Left: a hold of 10 s or more and the loop seam (criterion stays open); the Silver Grand LLE run decays early (not attributed).

2026-12-26 (later): 60 ARM voices confirm the loop words and the `F+6` law; the held envelope matches the LLE within 1.0 dB with `F+7` on by default ([piano-hold-decay](../docs/research/piano-hold-decay.md), D1726, PR #1726). Left: the two owner / hardware items above.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: hardware.** A 10 s or longer held note from hardware (OQ20) and owner confirmation of the D243 reversal.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Confirm the D243 reversal (D255) and a hardware hold of 10 s or more (OQ20).
