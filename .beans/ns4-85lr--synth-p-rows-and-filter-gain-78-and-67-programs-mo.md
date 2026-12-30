---
# ns4-85lr
title: 'Synth P rows and filter gain: 78 and 67 programs move, no clip improves'
status: in-progress
type: task
priority: low
created_at: 2026-12-18T22:05:14Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-4qrk
---

**Context**: firmware-parity-audit rows 2 and 3: --synth-filter-gain (78 programs over, median 2.6 dB) and --synth-oracle (67) with Smooth Lead 0.00 and A:25 +0.40 / +0.12.

**Higher Goal**: know which synth P-row path matches the hardware.

**Acceptance Criteria**
- [ ] One hardware clip that separates the flags from the default, or the flags retired as research aids
- [x] Table row updated in firmware-flag-audit.md

**Out of Scope**: filter law factors (D132).

## Status 2026-12-19 (open, blocked on local clips)

No code defect: 78 and 67 programs are a deliberate level change; both flags fail the D22 bar on the 16 committed clips. `tools/synth_flag_guard.py` reproduces it, and a fresh 351-program census (v1.66 bank) is in `docs/research/data/synth-p-rows-census.csv`. Missing: the 16-clip re-run on current main and two single-note recordings; commands in `docs/research/synth-p-rows-clip-separation.md` s4.

## Emulation comparison (2026-12-23)

[synth-cutoff-factors-vs-lle](../docs/research/synth-cutoff-factors-vs-lle.md) section 3: `--synth-filter-gain` adds 3.4 to 5.2 dB the full emulation does not have; `--synth-p coupled` is closer than the default on four of seven oscillator row levels. No hardware clip in that comparison; on the committed clips `--synth-oracle` still fails the D22 bar, so the emulation and the clips disagree.

2026-12-26 sweep: left: a hardware clip that separates the flags from the default, or retiring them ([synth-p-rows-clip-separation](../docs/research/synth-p-rows-clip-separation.md), follow-ups).

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: owner's PC, DAW or private files.** Needs the 16-clip guard re-run with the local Part A video (then flip or retire) or a new hardware clip.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. A clip that separates the two flags, or retire them.
