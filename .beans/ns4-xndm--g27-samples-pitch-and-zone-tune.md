---
# ns4-xndm
title: 'Synth audit G27: SAMPLES pitch: 12-TET from the zone root, firmware zone key and tune unknown'
status: in-progress
type: task
priority: normal
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
Gap G27 of the fast synth engine audit ([synth-fast-engine-audit](../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): SAMPLES pitch: 12-TET from the zone root, firmware zone key and tune unknown. Rank 11 of 34: 119 factory programs, 215 sounding layers, audibility 2 of 5, score 238.

Now: `voice_alloc.rs:100-115` (ASSUMED, `tests_sample_pitch.rs:26`); `--sample-pitch fw` (VERIFIED law, ASSUMED entry `e`) is off; the kernel key ignores Octave Shift.

Why this audibility: The pitch law is plain 12-TET from the zone root; the ARM feeds a per-zone key and tune (about +3.7 semitones on the first zones) that the engine does not model, but no recording shows an audible detune.

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/` with Checked, Sources, Question, Implications, Follow-ups: Source of `[zone + 0x60]` and `[zone + 0x10]` in the sample map; writer of the pitch entry `e` (OQ22, eight hunts without result).
- [x] LLE trace taken (or recorded as not needed): SMP / SY trace of the per-voice step word for 5 keys of one multisample.
- [ ] Hardware recording compared (or recorded as not available): A sustained sample at A4 against a tuner.
- [x] Engine change with a unit test that fails without it and provenance tags (VERIFIED / EMPIRICAL / ASSUMED) on every new constant: Take the step from the traced word (`sinc/step_join.rs`), make the kernel key include Octave Shift.
- [x] `docs/specs/synth-engine.md` and the audit table updated in the same commit; `python tools/check_tests.py` and the checks of `AGENTS.md` pass

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
None yet: audit entry only. Related: `ns4-hdqg`, `docs/research/sy-pitch-writer-static-census.md`.

(2026-12-23: sample layers in progress in a parallel session; text not re-audited.)

2026-12-25 audit: `--sample-pitch fw` is ported, opt-in.

2026-12-26 sweep: box 2 met by [sample-pitch-census](../docs/research/sample-pitch-census.md): LLE step word traced at keys 36, 60, 84 over 113 programs (not 5 keys of one multisample as first asked).
left: tuner recording, the kernel key still uses the struck note (`synth/render.rs`, `kernel_for_key(v.note)`), `--sample-pitch fw` is off by default, and the audit and spec update with that.

2026-12-26 W18: under `--sample-pitch fw` the kernel key carries Octave Shift (same kernel as the LLE on 921 of 922 plain voices) and the sample's `\0map` fine tune is applied (909 of 922 within 0.02 cents) ([sample-pitch-census](../docs/research/sample-pitch-census.md) sections 12 and 13). Left: tuner recording (not available in the cloud), the default flip (owner).

2026-12-26 web hunt: no dry, long sample note alone was found in public audio ([synth-recordings-web-hunt](../docs/research/synth-recordings-web-hunt.md)). Left: tuner recording, default flip (owner).

2026-12-26 forum recordings ([forum-two-grands-reverb-smp](../docs/research/forum-two-grands-reverb-smp.md)): the sample layer of thread 27487 is not in the factory bank or vendor catalog, so it gives no tuner comparison.

2026-12-26 forum recordings ([forum-threads-26947-26877-24461-24350-hardware](../docs/research/forum-threads-26947-26877-24461-24350-hardware.md) s6): a held sample cello chord on a real Stage 4 is pitched within 1 cent of the core, default and `--sample-pitch fw` alike (three roots, reverberant, not a tuner at A4). The hardware box stays open for a dry take; default flip stays with the owner.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: hardware.** Tuner comparison of a dry sustained sample at A4; the default flip is done (D1769, accepted 2026-12-27).

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. Tuner check of a dry sample, or the owner accepts "not available".
