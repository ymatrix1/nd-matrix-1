---
# ns4-o000
title: 'Synth audit G10: Filter envelope depth: 8 octaves model against the 127 semitone firmware law'
status: in-progress
type: task
priority: high
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
Gap G10 of the fast synth engine audit ([synth-fast-engine-audit](../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): Filter envelope depth: 8 octaves model against the 127 semitone firmware law. Rank 5 of 34: 190 factory programs, 345 sounding layers, audibility 3 of 5, score 570.

Now: Default: `2^(amount x 8 x level)` octaves (`render.rs:531-537`, EMPIRICAL, one clip +/-1 octave). Firmware: 127 semitones (10.58 octaves) in the cutoff index sum, VERIFIED at the oracle, opt-in `--synth-fw-env-law` because the clips score worse ([default-flip-audit](../docs/research/default-flip-audit.md) s1, [synth-0x2f-filter-env-adr](../docs/research/synth-0x2f-filter-env-adr.md)).

Why this audibility: The filter envelope sweeps most factory sounds (345 layers with a non-zero amount); a depth error changes the tone of the attack on a whole class of programs.

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/` with Checked, Sources, Question, Implications, Follow-ups: Which part of the envelope to cutoff chain (sustain 0.5, rates, knob law, display-to-word map) makes the verified law sound wrong.
- [x] LLE trace taken: the held peak of the envelope at Env Amt 0.25, 0.5 and 0.7 on the full machine, LP12, LP24, HighPass and BandPass ([synth-filter-env-amount-vs-lle](../docs/research/synth-filter-env-amount-vs-lle.md)). The shape over time at those amounts is not traced.
- [x] Hardware recording compared (or recorded as not available): Filter sweep of a saw at three Env Amt values with fixed decay, spectrogram.
- [ ] Engine change with a unit test that fails without it and provenance tags (VERIFIED / EMPIRICAL / ASSUMED) on every new constant: Make the firmware law the default together with G08 and G09 after the clips improve.
- [ ] `docs/specs/synth-engine.md` and the audit table updated in the same commit; `python tools/check_tests.py` and the checks of `AGENTS.md` pass

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
The 127 semitone law (`--synth-fw-env-law`) matches the full machine; the 8 octave default does not. Open: the default flip, which belongs with `--synth-filter-law 1.0`, and the hardware comparison. Related: `ns4-lvl1`, `ns4-ael4`.

(2026-12-23: synth envelope in progress in a parallel session; text not re-audited.)

2026-12-26 sweep: left: why the verified law scores worse on the clips, the hardware sweep, the default flip (`synth_fw_env_law` is off outside Ladder24, D1326, D1302) and the audit and spec update with it.

2026-12-26: still true on main for LP12, LP24, HighPass and BandPass (Ladder24 is fixed, D1302). No flip: the verified law needs cutoff factor 1.0 ([synth-filter-env-amount-vs-lle](../docs/research/synth-filter-env-amount-vs-lle.md)), which the owner declined (D1467).

2026-12-26 (W18): why the verified law sounded wrong: it was judged with the fitted factors, which partly stand in for the short envelope ([synth-filter-law-env-census-w18](../docs/research/synth-filter-law-env-census-w18.md)). No Env Amt sweep recording exists here (recorded as not available). Default flip waits for the owner (D1712).

2026-12-27 (D1743): both laws stay opt-in. The clip loss is explained, not proven, by velocity, mod wheel and aftertouch the harness assumes ([synth-filter-clip-gap](../docs/research/synth-filter-clip-gap.md)).

2026-12-28 audit (`origin/main` @ `e0c1faaf9`): **Still holds: PARTIAL (YES for LP12, LP24, HighPass, BandPass; NO for Ladder24).** `FirmwareOptions::default()` and `firmware_all()` keep `synth_fw_env_law: false` and `synth_fw_env_law_ladder: true` (`render_opts.rs:1229-1230,1557-1558`). `render.rs:974-983` applies the 127-semitone firmware law on Ladder24 (D1302) and keeps `2^(amount * env_octaves * level)` on the other four filter types. No code change here: kept opt-in as a pair with `--synth-filter-law 1.0 --synth-knob-words` by D1712 and D1743, and local firmware/LLE/clips are absent. (Note: `SynthLayer::legacy` and `SynthLayer::new` in `synth/mod.rs` leave `fw_env_law_ladder: false`, while `FirmwareOptions` sets it `true`.)

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Default flip of the envelope law (D1712, D1743).
