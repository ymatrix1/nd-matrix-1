---
# ns4-9xuk
title: 'Synth audit G26: SAMPLES loops: loop points and crossfade unverified, no release samples'
status: in-progress
type: task
priority: low
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-26T03:00:00Z
parent: ns4-lle1
---

## Context
Gap G26 of the fast synth engine audit ([synth-fast-engine-audit](../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): SAMPLES loops: loop points and crossfade unverified, no release samples. Rank 15 of 34: 97 factory programs, 160 sounding layers, audibility 2 of 5, score 194.

Now: Loop end = stroke end, no cross-fade for `.nsmp4` (`sample_osc.rs:61-110`, `synth_sample.rs:129,140`), no release sample code ([synth-sample-kernel-rule](../docs/research/synth-sample-kernel-rule.md) s4).

Why this audibility: 160 sample layers loop; wrong loop points or no cross-fade would be heard as a click or a timbre change in the sustain; unverified rather than known wrong.

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/` with Checked, Sources, Question, Implications, Follow-ups: The loop words the SY reads and the release behaviour of a looped sample.
- [x] LLE trace taken (or recorded as not needed): read pointer wrap and any cross-fade. Not the 6 s trace first asked for: the chain fed run of `crates/nord-lle/tests/sy_sample_loop.rs` shows the ring over the loop end with no cross-fade; release was traced apart (6,000 ticks, words only).
- [x] Hardware recording compared (or recorded as not available): A held looped sample, 6 s, spectrogram.
- [x] Engine change with a unit test that fails without it and provenance tags (VERIFIED / EMPIRICAL / ASSUMED) on every new constant: Honour the traced loop and release rules.
- [ ] `docs/specs/synth-engine.md` and the audit table updated in the same commit; `python tools/check_tests.py` and the checks of `AGENTS.md` pass

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
None yet: audit entry only. Related: `ns4-hdqg`.

(2026-12-23: sample layers in progress in a parallel session; text not re-audited.)

2026-12-24: release traced in the LLE: it sends the SY nothing new, so the engine keeps looping through release (inferred, the wrap itself was not observed), and the factory bank has no release samples ([synth-sample-loop-words](../docs/research/synth-sample-loop-words.md) section 6). No hardware recording is available. The loop decay rate (OQ96) and the seam were answered later the same day by PR 1556.

2026-12-25 audit: `--sample-loop-fw` is ported, opt-in; release check in #1445.

2026-12-26 sweep: box 4 met by opt-in `--sample-loop-fw` (PR 1556, tests in `crates/nord-core/src/synth/sample_loop.rs` and `render_opts_sample_loop.rs`); release needs no engine change (PR 1445).
left: the G26 row of [synth-fast-engine-audit](../docs/research/synth-fast-engine-audit.md) is not updated (the spec is); the default flip stays with the owner.

2026-12-26 W18: the G26 rows of the audit are updated; 384 program sweep in [sample-pitch-census](../docs/research/sample-pitch-census.md) section 13. Left: default flip (owner), sample by sample audio comparison with the LLE.
