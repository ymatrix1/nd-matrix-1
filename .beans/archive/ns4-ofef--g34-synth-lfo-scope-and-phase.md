---
# ns4-ofef
title: 'Synth audit G34: LFO scope: one free-running phase per layer, no key sync or delay'
status: completed
type: task
priority: normal
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-26T19:00:00Z
parent: ns4-lle1
---

## Context
Gap G34 of the fast synth engine audit ([synth-fast-engine-audit](../../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): LFO scope: one free-running phase per layer, no key sync or delay. Rank 12 of 34: 109 factory programs, 156 sounding layers, audibility 2 of 5, score 218.

Now: One free-running phase per layer, no key sync, no delay (`render.rs:19-20`); S/H is a sin-hash (ASSUMED).

Why this audibility: 109 programs use an LFO; behaviour at note-on (key sync, per-voice phase, fade) is unverified, audible mainly on slow LFOs and S/H.

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/` with Checked, Sources, Question, Implications, Follow-ups: LFO state per voice or per layer in the firmware stage and its phase reset.
- [x] LLE trace taken (or recorded as not needed): PNO core 1 LFO words ([dsoundman-synth-lfo](../../docs/research/dsoundman-synth-lfo.md) s6): rate words at two note-ons.
- [x] Hardware recording compared (or recorded as not available): A 0.5 Hz triangle on pitch, two notes 0.7 s apart.
- [x] Engine change with a unit test that fails without it and provenance tags (VERIFIED / EMPIRICAL / ASSUMED) on every new constant: Per-voice phase if the firmware has it; real S/H.
- [x] `docs/specs/synth-engine.md` and the audit table updated in the same commit; `python tools/check_tests.py` and the checks of `AGENTS.md` pass

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
2026-12-23: `--synth-fw-lfo-gen` (default off) ports the firmware's wave phases, S&H generator, smoother and the program's Master Clock sync ([synth-lfo-law](../../docs/research/synth-lfo-law.md)). The firmware keeps one phase per layer, so no per-voice phase was added. Hardware recording: not available. Open: whether a key press or a program load resets the phase (a key press in the harness boot state only plays the piano).

2026-12-24: the program's Master Clock sync no longer needs `--synth-fw-lfo-gen`: it is opt-in (`--synth-lfo-clock` turns it on), after factory A:17 Dual Gates played its synced filter LFOs free ([video-presets-a17-a36](../docs/research/video-presets-a17-a36.md)).

Related: `docs/research/dsoundman-synth-lfo.md`.

2026-12-25 audit: LFO state and phase reset are in [synth-lfo-law](../../docs/research/synth-lfo-law.md) s1 and s4. Open: the trace box (rate words at two note-ons).

2026-12-26: full machine run, three note-ons write no LFO word ([synth-lfo-law](../../docs/research/synth-lfo-law.md) s4): no key sync for a free-running LFO, as the firmware (KB Sync of a synced LFO stays ASSUMED). `--synth-fw-lfo-gen` stays opt-in (smoother pass rate and clock unit ASSUMED).

2026-12-26 closed: every criterion is ticked and `cargo test -p nord-core --lib fw_lfo` passes (16). `--synth-fw-lfo-gen` stays opt-in (owner, D22). Open PR #1558 (program clock sync on by default) is a separate flip and carries its own note.
