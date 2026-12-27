---
# ns4-gxha
title: 'Synth audit G05: Filter type LP+HP (raw 3) plays as LP12'
status: completed
type: task
priority: normal
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-27T12:00:00Z
parent: ns4-lle1
---

## Context
Gap G05 of the fast synth engine audit ([synth-fast-engine-audit](../../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): Filter type LP+HP (raw 3) plays as LP12. Rank 13 of 34: 40 factory programs, 52 sounding layers, audibility 5 of 5, score 200.

Now: Raw type 3 decodes as LP12 (`cbin/synth_raw.rs:43-47`, ASSUMED); the exact stage `fw_stage3.rs` is VERIFIED against the oracle but off (`--synth-stage3`, `tests_fw_stage3_golden.rs`). 52 sounding layers use it with the filter on.

Why this audibility: A different filter kind (the firmware stage is a peak / notch, not a 12 dB low pass) on 40 programs; the type is the front-panel LP+HP position.

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/` with Checked, Sources, Question, Implications, Follow-ups: How cutoff and resonance map to the stage parameters, and the level of the type ([synth-filter-t3](../../docs/research/synth-filter-t3.md)).
- [x] LLE trace taken (or recorded as not needed): SY filter trace for type 3 at 3 cutoff and 3 resonance values.
- [x] Hardware recording compared (or recorded as not available: none exists): LP+HP program (for example the factory programs that use it) against the emulator with `--synth-stage3`.
- [x] Engine change with a unit test that fails without it and provenance tags (VERIFIED / EMPIRICAL / ASSUMED) on every new constant: Make the stage the default for type 3 after the level and parameter map are fixed.
- [x] `docs/specs/synth-engine.md` and the audit table updated in the same commit; `python tools/check_tests.py` and the checks of `AGENTS.md` pass

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
Opt-in stage runs the chip cutoff and resonance words at the host rate; checked against the full emulation (research section 5). Default flip left to the flips session. Related: `docs/research/synth-filter-t3.md`, `ns4-jfym`.

2026-12-26 sweep: left: `--synth-stage3` is still off by default (`render_opts.rs`), so boxes 4 and 5 are open; the flip needs the owner. No hardware recording exists ([synth-filter-t3](../../docs/research/synth-filter-t3.md)).

2026-12-26 (W18): pull request 1595 makes `--synth-stage3` the default, so no second change is made here. On current main it takes Danceflr Peak MW from -20.4 to -3.3 dB of the census median ([synth-quiet-filter-w18](../../docs/research/synth-quiet-filter-w18.md)). Boxes 4 and 5 close when 1595 merges.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** PR #1595 merged on 2026-12-27: `--synth-stage3` is the default (D1595), so no engine change is left for box 4. Left: `docs/specs/synth-engine.md` (the raw type 3 paragraph still says opt-in) and the G05 row of the audit (still says off), then tick boxes 4 and 5 (checked at `d6517707`).

2026-12-27: completed. The default came with [D1595](../../docs/decisions/D1595-five-synth-switches-default.md); the raw type 3 paragraphs of `docs/specs/synth-engine.md`, the G05 audit rows and manual features M31-12 and M31-13 now say so. The LP+HP chip of the Modern UI is not part of this bean (ns4-ctrl).
