---
# ns4-jlyy
title: 'Synth audit G21: Polyphony 16 per layer and quietest-voice stealing have no firmware evidence'
status: completed
type: task
priority: normal
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-26T17:00:00Z
parent: ns4-lle1
---

## Context
Gap G21 of the fast synth engine audit ([synth-fast-engine-audit](../../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): Polyphony 16 per layer and quietest-voice stealing have no firmware evidence. Rank 8 of 34: 275 factory programs, 533 sounding layers, audibility 1 of 5, score 275.

Now: 16 voices per layer, 3 pools (docs say 46; `synth/mod.rs:235`), steal the quietest amp envelope, no release-first rule (`voice_alloc.rs:82-98`, untagged, no steal test). Unison costs no voices.

Why this audibility: Only heard when more than 16 voices of one layer are active (long releases with the pedal, big chords); there is no evidence either way.

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/` with Checked, Sources, Question, Implications, Follow-ups: The firmware voice count, the pool split between layers, and the steal order.
- [x] LLE trace taken (or recorded as not needed): SY / SMP trace of 20 note-ons on one layer: which record is reused ([sy-live-chip](../../docs/research/sy-live-chip.md) lists it as open).
- [x] Hardware recording compared (or recorded as not available): Hold 20 notes on a pad and listen for the dropped one.
- [x] Engine change with a unit test that fails without it and provenance tags (VERIFIED / EMPIRICAL / ASSUMED) on every new constant: Set the pool size and policy from the trace; add the steal test that is missing today.
- [x] `docs/specs/synth-engine.md` and the audit table updated in the same commit; `python tools/check_tests.py` and the checks of `AGENTS.md` pass

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
Related: `docs/research/sy-live-chip.md`.

2026-12-25 audit: `--synth-fw-voice-pool` is ported, opt-in (PR 1419).

2026-12-26: the pool is the default ([D1599](../../docs/decisions/D1599-synth-voice-pool-on-by-default.md)), `--legacy-synth-voice-pool` opts out. Analog, Wave and FM layers only; checked on the ARM and on the full machine ([synth-voice-pool](../../docs/research/synth-voice-pool.md) s2.1). Hardware recording: not available.

Open: sample layers have 56 voices in the firmware ([synth-voice-pool](../../docs/research/synth-voice-pool.md) s2.2). Their steal order and the mix with other layers are not settled.

- [x] Sample layer pool ported

2026-12-26: sample layers share the 48 voices and 56 sample records ([synth-voice-pool](../../docs/research/synth-voice-pool.md) s2.4, ARM and LLE). The "56 voices" above was the record count. Hardware recording: not available.
