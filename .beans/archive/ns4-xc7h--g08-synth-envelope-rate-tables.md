---
# ns4-xc7h
title: 'Synth audit G08: Envelope rate tables are the stale sweep (up to 2.5x off)'
status: completed
type: task
priority: high
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-23T00:00:00Z
parent: ns4-lle1
---

## Context
Gap G08 of the fast synth engine audit ([synth-fast-engine-audit](../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): Envelope rate tables are the stale sweep (up to 2.5x off). Rank 4 of 34: 289 factory programs, 581 sounding layers, audibility 2 of 5, score 578.

Now: Knob index and record stepping are VERIFIED, the default tables are the stale sweep (`synth/fw_env_rates.rs:122`; 104 of 129 indexes off by more than 2 %). The settled tables are VERIFIED (D237, `synth-env-pass-period.md`) and opt-in (`--synth-settled-rates`).

Why this audibility: Attack, decay and release times are off by up to 2.5x at some knob values; heard as timing, but the settled tables alone made 7 to 8 of 17 clips worse, so the true error is not isolated.

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/`: the settled tables are the firmware's ([synth-env-pass-period](../docs/research/synth-env-pass-period.md), D237).
- [x] LLE trace taken: the per-pass filter envelope falls as the settled table says at decay knob 37 ([synth-filter-env-floor](../docs/research/synth-filter-env-floor.md)) and the amp follows the settled tables within 1.5 dB down to -44 dB ([synth-amp-env-no-stop](../docs/research/synth-amp-env-no-stop.md)).
- [x] Hardware recording: not available for an amp only patch. The clip score of D237 (2.821 against 2.668) stays unexplained.
- [x] Engine change with a test: `--synth-settled-rates` is the default since D1314a (`--legacy-synth-settled-rates` opts out; test in `render_opts.rs`).
- [x] Spec and audit table updated.

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
Closed on 2026-12-24: the default flip was done by D1314a (PR #1314), before G10 and not after it as this bean first planned. Only the bean, the audit table and a stale spec sentence changed here.
