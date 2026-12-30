---
# ns4-om1b
title: 'Synth audit G02: Unison knob ignored on firmware-stage ANALOG waves'
status: in-progress
type: task
priority: normal
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
Gap G02 of the fast synth engine audit ([synth-fast-engine-audit](../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): Unison knob ignored on firmware-stage ANALOG waves. Rank 7 of 34: 95 factory programs, 127 sounding layers, audibility 4 of 5, score 380.

Now: The stage branch (`render.rs:361`) runs before the unison branch (`render.rs:366`); stage waves play their fixed P-word unison. The kOscUnison to stage-word mapping is not captured ([synth-unison-level](../docs/research/synth-unison-level.md) follow-up 2, OQ22).

Why this audibility: The Unison knob is the main fattening control of leads and pads; on SUPER, MULTI, SHAPE and SYNC waves it does nothing (127 layers).

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/` with Checked, Sources, Question, Implications, Follow-ups: How the ARM turns `kOscUnison` into the stage P-block words (voice ratios and weights `a`, `b`) for each stage family.
- [x] LLE trace taken (or recorded as not needed): ORG core 2 stage run with `kOscUnison` 0..3 on SUPER 0, MULTI 1, SHAPE 0: the P-block words per voice.
- [ ] Hardware recording compared (or recorded as not available): Unison 0 / 1 / 2 / 3 on Super Saw and on a SHAPE wave, level and spectrum.
- [x] Engine change with a unit test that fails without it and provenance tags (VERIFIED / EMPIRICAL / ASSUMED) on every new constant: Feed the stage with the captured unison words; keep the VA path as is.
- [x] `docs/specs/synth-engine.md` and the audit table updated in the same commit; `python tools/check_tests.py` and the checks of `AGENTS.md` pass

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
None yet: audit entry only. Related: `ns4-jc3j`, `docs/research/synth-unison-level.md`.

2026-12-24: the `None yet: audit entry only` line above is out of date: two boxes are ticked and `--synth-stage-unison` exists (`crates/nord-core/src/render_opts.rs:721`).

2026-12-25 audit: `--synth-stage-unison` is ported, opt-in.

2026-12-26 sweep: left: P-block words for Unison 0 to 3 on SUPER 0, MULTI 1 and SHAPE 0 (the mapping is still ASSUMED for stage types other than saw and SUPER 3, [synth-stage-unison](../docs/research/synth-stage-unison.md)) and the hardware recording; `--synth-stage-unison` stays opt-in.

2026-12-26 (W15): `a = b = Unison` and the block words are VERIFIED for all 74 types ([w15-synth-probes](../docs/research/w15-synth-probes.md) s2). No separate LLE trace needed: the words are what the ARM sends, and the stage sweep at Unison 0..3 exists. Left: hardware recording.

2026-12-26 web hunt: no public Unison 0 against N pair on one note was found ([synth-recordings-web-hunt](../docs/research/synth-recordings-web-hunt.md)); new amazona program and audio pairs are mixed. Left: hardware recording; video leads are listed for the owner.

2026-12-26 forum pairs ([forum-synth-pairs-law-hall-unison](../docs/research/forum-synth-pairs-law-hall-unison.md) s5): with stage unison on the core is 3 to 3.5 dB wider than off, towards the hardware; no Unison 0 take and no Super Saw, so level is still unmeasured. Left: hardware recording of Unison 0 to 3.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: hardware.** Unison 0 to 3 recording on Super Saw and a SHAPE wave; public hunts found none, so the owner could close the box under its 'recorded as not available' clause.

2026-12-28 audit (`origin/main` @ `e0c1faaf9`): **Still holds: PARTIAL (NO with a readable OS update file, YES without one).** Since D1666, `render_opts.rs:2073-2084` turns `synth_stage_unison` on automatically when `NS4_WAVE_TABLES` points to a readable OS update file; `render.rs:554-621` then feeds the captured lane/word rows (and `FwStage::ShapeSaw` always gets them). Without the file (and without `--synth-stage-unison`), it stays deliberately `false` per D1666 because the ASSUMED start phases make SUPER 6 to 20 dB too wide. No code change here. Two items remain open: the hardware Unison 0..3 recording, and the LLE mismatch of `--synth-stage-unison` without `--synth-unison-sync` (single oscillator stages of SYNC, SHAPE and SHAPE SINE up to 4.5 dB low and too wide, [synth-stage-unison](../docs/research/synth-stage-unison.md)); turning sync on was left to the owner (D1467). Updated the stale G02 row in `docs/research/synth-fast-engine-audit.md`.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. Unison 0 to 3 recording, or the owner accepts "not available".
