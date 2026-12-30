---
# ns4-96r4
title: 'Synth audit G30: Filter Drive is decoded but plays nothing on the strip chain'
status: in-progress
type: task
priority: normal
created_at: 2026-11-28T20:30:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
Gap G30 of the fast synth engine audit ([synth-fast-engine-audit](../docs/research/synth-fast-engine-audit.md), bean `ns4-3hga`): Filter Drive is decoded but plays nothing on the strip chain. Rank 10 of 34: 80 factory programs, 110 sounding layers, audibility 3 of 5, score 240.

Now: `filter_drive` is decoded (`cbin/synth_preset.rs:418`) and only used by the legacy ZDF branch (`render.rs:605,640`); the strip chain ignores it. The drive byte does not move the stage record ([synth-env-oracle-trace](../docs/research/synth-env-oracle-trace.md)); its DSP effect was never traced.

Why this audibility: 110 layers set Drive 1 to 3; whatever Drive does in the firmware (level, saturation) is absent.

## Higher Goal
Make the fast synth engine sound like the firmware on the factory programs that use this parameter, with the LLE (ARM0 + SHARC) as the reference once SY1SY2 and SMP are driven offline (epic `ns4-lle1`).

## Acceptance Criteria
- [x] Spec or firmware fact found and recorded in `docs/research/` with Checked, Sources, Question, Implications, Follow-ups: Where `kFltDrive` lands (strip word, filter stage input gain or a separate saturator).
- [x] LLE trace taken (or recorded as not needed): SY filter stage run with drive 0..3 at fixed input.
- [ ] Hardware recording compared (or recorded as not available): Saw through a closed LP24 at Drive 0 and 3: level and harmonics.
- [x] Engine change with a unit test that fails without it and provenance tags (VERIFIED / EMPIRICAL / ASSUMED) on every new constant: Add the drive stage per the trace; test against the recorded words.
- [x] `docs/specs/synth-engine.md` and the audit table updated in the same commit; `python tools/check_tests.py` and the checks of `AGENTS.md` pass

## Out of Scope
Any other gap of the audit; flipping a default without owner approval and a hardware or oracle comparison; committing firmware bytes, bank data or recordings (D20, D128).

## Summary of Changes
Opt-in `--synth-filter-drive` ([synth-filter-drive](../docs/research/synth-filter-drive.md)). Open: no audio comparison with the chip or hardware. Related: `ns4-wdo6`.

2026-12-23: audio compared with the LLE on six programs re-saved at Drive 0..3. The stage sits after the amp envelope and velocity, not before (fixed). Two programs match within 0.2 dB; the other four differ through the level reaching the stage (other synth gaps). Factory use: 77 programs, 106 layers. Open: hardware recording, the level reaching the stage on SHAPE and SUPER.

2026-12-26 sweep: left: the hardware comparison at Drive 0 and 3. The [pluck recording](../docs/research/synth-pluck-hardware-vs-lle-drive-envelope.md) is a Drive 1 program only, and [synth-filter-drive](../docs/research/synth-filter-drive.md) says hardware comparison was not done.

2026-12-26 web hunt: no public Drive 0 against 3 pair was found ([synth-recordings-web-hunt](../docs/research/synth-recordings-web-hunt.md)); the new material with Drive is mixed with other layers. Left: hardware recording.

2026-12-26 forum pairs ([forum-synth-pairs-law-hall-unison](../docs/research/forum-synth-pairs-law-hall-unison.md) s6): the Drive 1 and 2 layers are not isolated and their pairs are not confirmed or depend on aftertouch. Left: hardware recording at Drive 0 and 3.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: hardware.** Drive 0 against 3 recording; the owner could instead accept the web search as not available (synth-recordings-web-hunt Implications), which would finish the bean.

2026-12-28 audit (`origin/main` @ `e0c1faaf9`): **Still holds: NO (original bug fixed).** `FirmwareOptions::default()` and `firmware_all()` set `synth_filter_drive: true` (`render_opts.rs:1235,1563`, D1595), wired to all three layers `synth_a`, `synth_b`, `synth_c` (`render_opts.rs:2944,2946,2954`). The strip chain runs `fw_voice_drive` whenever `strip.is_some() && self.fw_filter_drive && (self.filter_on || self.fw_drive_filter_off)` (`render.rs:1153-1155`). No code change here; `fw_voice_drive.rs` and `synth-filter-drive.md` were also touched by PR #1958 (merged). Only the Drive 0 vs 3 hardware recording criterion remains open. Updated the stale G30 row in `docs/research/synth-fast-engine-audit.md`.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. Drive 0 vs 3 recording, or the owner accepts "not available".
