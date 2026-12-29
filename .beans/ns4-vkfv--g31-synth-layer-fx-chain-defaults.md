---
# ns4-vkfv
title: 'Synth audit G31: Per-layer FX chain: engine reverb FDN and Mod 2 / amp stand-ins by default'
status: in-progress
type: task
priority: normal
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
Gap G31 of the fast synth engine audit ([synth-fast-engine-audit](../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): Per-layer FX chain: engine reverb FDN and Mod 2 / amp stand-ins by default. Rank 6 of 34: 265 factory programs, 524 sounding layers, audibility 2 of 5, score 530.

Now: Reverb, Amp LP24 / HP24, Ensemble and the delay modes are engine models by default; the firmware reverb ports are VERIFIED against the oracle but off by owner veto; Mod 2 on synth chains borrows the piano unit's words (`fx/firmware_fx.rs:169`, [effects-and-routing](../docs/specs/effects-and-routing.md)).

Why this audibility: Reverb is on in 265 of the synth programs, so any reverb mismatch is heard in most presets; the per-unit size is unknown, and the FX are audited elsewhere, hence 2.

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/` with Checked, Sources, Question, Implications, Follow-ups: Owner decision on the reverb ports and the Mod 2 per-layer words; both are tracked in the FX notes.
- [x] LLE trace taken (or recorded as not needed): FX chip is already driven (`fx-oracle-live.md`); a Mod 2 run with the synth layer's own words.
- [x] Hardware recording compared (or recorded as not available): Existing clips cover CHOR, PUMP, A:25 only: reverb type 3 and 4 (the commonest, 213 and 202 layers) need a recording.
- [x] Engine change with a unit test that fails without it and provenance tags (VERIFIED / EMPIRICAL / ASSUMED) on every new constant: Out of this audit: see the FX notes; listed here only for the population weight.
- [ ] `docs/specs/synth-engine.md` and the audit table updated in the same commit; `python tools/check_tests.py` and the checks of `AGENTS.md` pass

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
None yet: audit entry only. Related: `docs/research/fx-vs-oracle.md`, `docs/research/fx-reverb-colors.md`.

2026-12-23: the "Now" paragraph is stale. The firmware reverb is the default (D410), and so are LP24 / HP24 (D325), the Mod 2 ports including ENS (`FirmwareFx::ALL`) and the Mod laws (D380). The reverb half of the first criterion is decided. Remaining: Mod 2 on synth chains still uses the piano unit's words ([effects-and-routing](../docs/specs/effects-and-routing.md), ASSUMED), the synth unit's Amp EQ words are ported opt-in (`--eq-synth-words`, fx-eq-words s10), default off, and there is no recording for reverb types 3 and 4. Delay modes: ported opt-in (#1223, #1227, #1244, #1256, #1272).

2026-12-24: the `None yet: audit entry only` line above is out of date; see the 2026-12-23 note below it.

2026-12-25 audit: Mod 2 synth words open (#1467).

2026-12-26 sweep: Mod 2 synth unit words are the default since D1467 (PR 1467, `--legacy-mod2-unit-words`), so the Mod 2 remainder noted on 2026-12-25 is closed.
left: hardware recording for reverb types 3 and 4, and the G31 rows of [synth-fast-engine-audit](../docs/research/synth-fast-engine-audit.md) still name Mod 2 as open.

2026-12-26 web recordings ([web-recordings-piano-fx](../docs/research/web-recordings-piano-fx.md) s3): four signature demo tails of Stage chorale read T60 1.4 to 2.6 s; default and LLE ring 4 to 4.8 s, the captured words about 1.1 s (clean pairs). Raw type 3 is compared and disagrees; raw type 4 (Hall) still has no clean tail, so the criterion stays open. No default change (owner decision).

2026-12-26 forum recordings ([forum-two-grands-reverb-smp](../docs/research/forum-two-grands-reverb-smp.md)): three string stabs on a real Stage 4 give Stage tails of T60 1.5 s; default far longer, captured words 1.3 s. No default change (owner).

2026-12-26 forum pair ([forum-synth-pairs-law-hall-unison](../docs/research/forum-synth-pairs-law-hall-unison.md) s4): a clean raw type 4 (Hall) tail decays at 6 to 7 dB/s on hardware, 9.5 in the core default, 14 with `--engine-reverb` and in the LLE (LLE run suspect). With raw type 3 compared before, the recording box is ticked. No default change.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** Add the G31 state (D410, D1467, D1314a, hardware tail results) to docs/specs/synth-engine.md, fix the audit section 6 G31 row, run the checks, tick the last box. Full remainder: synth-engine.md was not updated for G31 and the audit section 6 row still names Mod 2 synth words as missing.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Spec and audit row G31, then the checks. Doable now.
