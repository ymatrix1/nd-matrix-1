---
# ns4-dxud
title: 'Synth audit G03: Unison level 3 to 6 dB low on the VA and WAVE paths'
status: in-progress
type: task
priority: low
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
Gap G03 of the fast synth engine audit ([synth-fast-engine-audit](../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): Unison level 3 to 6 dB low on the VA and WAVE paths. Rank 19 of 34: 36 factory programs, 45 sounding layers, audibility 4 of 5, score 144.

Now: Level `1 / sqrt(N)` (`render.rs:118-131`, EMPIRICAL); the firmware weights `0.92388 / 0.38268` are VERIFIED words (`--synth-unison-weights`, D178) and stay off until the SHAPE / MULTI / SUPER rows are refit (D194).

Why this audibility: Native unison is 3 to 6 dB low per channel on the VA and WAVE paths (36 programs).

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/` with Checked, Sources, Question, Implications, Follow-ups: Phase-averaged oracle level for the unison lane mix.
- [x] LLE trace taken (or recorded as not needed): ORG trace with the weights words on a PURE saw.
- [ ] Hardware recording compared (or recorded as not available): Unison 0..3 level on a saw, one note.
- [ ] Engine change with a unit test that fails without it and provenance tags (VERIFIED / EMPIRICAL / ASSUMED) on every new constant: Flip `synth_unison_weights` after the row refit.
- [ ] `docs/specs/synth-engine.md` and the audit table updated in the same commit; `python tools/check_tests.py` and the checks of `AGENTS.md` pass

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
None yet: audit entry only. Related: `docs/research/synth-unison-level.md`.

2026-12-23: #1151 (D1151) made the opt-in `--synth-unison-weights` sum as loud as one voice, analog and wavetable only. The default is unchanged.

2026-12-23: the onset half of the gap is separate from the level: opt-in `--synth-unison-sync` starts the ANALOG unison voices in phase, as the LLE does ([synth-unison-phase](../docs/research/synth-unison-phase.md)).

2026-12-24: with `--synth-unison-weights` the native Unison 1 and 3 levels of PURE square and saw are within 0.2 dB of the LLE; nothing further to port for the level on these waves. The default flip is the open item.

2026-12-24: the `None yet: audit entry only` line above is out of date; see the dated notes below it.

2026-12-25 audit: level port is default (D1314a); hardware box open.

2026-12-26 sweep: left: a phase-averaged oracle level and a hardware recording. `synth_unison_weights` is on by default (D1314a), but the row refit named in box 4 has no record and the audit row for G03 still says the switch is off.

2026-12-26 (W15): phase-averaged level is 0.000 dB against Unison 0 on every single-oscillator stage type ([w15-synth-probes](../docs/research/w15-synth-probes.md) s3). Left: hardware recording, the row refit record and the audit row.

2026-12-26 web hunt: no public Unison 0 against N pair on one note was found ([synth-recordings-web-hunt](../docs/research/synth-recordings-web-hunt.md)). Left: hardware recording, the row refit record and the audit row; video leads are listed for the owner.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** Measure the SHAPE triangle, MULTI and SUPER rows against the LLE with the D1314a unison level on, and record whether a refit is still needed. Full remainder: Hardware recording of Unison 0 to 3, plus the row refit that box 4 names and has no record.

2026-12-28 audit (`origin/main` @ `e0c1faaf9`): **Still holds: NO (level bug fixed).** `FirmwareOptions::default()` and `firmware_all()` set `synth_unison_weights: true` (`render_opts.rs:1226,1554`, D1314a), wired to `synth_a`, `synth_b`, `synth_c` (`render_opts.rs:2928-2930`). `render.rs:184-191` applies `unison_voice_gain(uni_count, true)` = `sqrt(2 / N)` (`synth_tables.rs:53-61`) on `Analog | Wavetable`. No code change here: (1) the weak-channel pan ratio at `render.rs:194` was being modified by PR #1948 (since merged), so those lines were left untouched; (2) measuring the SHAPE triangle, MULTI, and SUPER rows against the LLE requires local firmware/LLE data not present here (`.reference/` and `target/fw_unpacked/` absent). Hardware Unison 0..3 recording remains open.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Record the SHAPE triangle, MULTI and SUPER row refit; hardware box.
