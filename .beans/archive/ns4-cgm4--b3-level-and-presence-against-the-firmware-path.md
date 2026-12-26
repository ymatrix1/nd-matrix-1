---
# ns4-cgm4
title: B3 level and presence against the firmware path
status: completed
type: task
priority: normal
created_at: 2026-12-08T13:00:02Z
updated_at: 2026-12-26T00:00:00Z
---

## Context
B3 sits +3.6 dB over the LLE clip-equivalent, presence -3.0 / brilliance +1.3 dB on the merged note stream, 1.5 to 3 kHz lines absent (peakiness 11.8 against 22.0 dB); the census shows the lane far below native in 5 of 26 organ programs (Windhoek B3 II -17.3 dB). audio-remaining rows 3, 9, 23, 25; D220, D225. Brief: `C:\tmp\audio-prompts\next\10-b3-level-and-presence.md`.

## Higher Goal
Native B3 and the other organ models match the firmware path in level and presence.

## Acceptance Criteria
- [x] Gap table for the 26 organ programs, native against LLE lane (`tools/compare_core_lle.py` convention), cause per program
- [x] Opt-in fix for what the evidence supports, with before/after numbers and tags (VERIFIED / EMPIRICAL / ASSUMED)
- [x] `B3Wheels` flip criterion (D225) reported against the numbers, decision left to the owner
- [x] Tests, spec, decision, honest list of what stays open

## Out of Scope
Leslie speed, `b3_bass_fw`, `farfisa_fw` while other PRs are open; inventing a hardware clip.

## Progress (Leslie part, 2026-12-24)
The firmware Leslie on the rotary programs is at level parity with the LLE once the cabinet tail is on: `NS4_LESLIE_TAIL` now takes the OS update file (`docs/research/leslie-cab-tables.md`). Still open for this bean: the organ level entering the processor (native over firmware 0.8 to 2.9 per program), which blocks `--leslie-drive program`, and the criteria above (B3 level and presence).

2026-12-25 audit: opt-in fix and numbers in D1394 and [organ-pipe-b3-chain](../../docs/research/organ-pipe-b3-chain.md) s2; the D225 flip was applied (D309). Open: the gap table with a cause per program.

2026-12-26 sweep: left: the gap table for the 26 organ programs with a cause per program ([organ-level-per-engine](../../docs/research/organ-level-per-engine.md) gives per-engine figures only). Box 4 evidence: D1394, D1486, `organ/output_level.rs` tests, `docs/specs/organ-engine.md`, [organ-pipe-b3-chain](../../docs/research/organ-pipe-b3-chain.md) s3 and s4.

## 2026-12-26
- Gap table with a cause per program: [organ-census-2026-12-26](../../docs/research/organ-census-2026-12-26.md) (27 programs with organ layer A sounding). B3 median on the firmware path 0.9 dB level and 3.0 dB colour with the rotary on, against 3.4 and 8.4 on the default path.
- Open, moved to the census note: the organ level entering the Leslie drive; the firmware path as default is a CPU decision.
