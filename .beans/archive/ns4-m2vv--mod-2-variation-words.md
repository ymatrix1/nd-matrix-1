---
# ns4-m2vv
title: 'FX Mod 2: FLANG and VIBE variations play their own firmware words (opt-in)'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
`fw_vibe_stage.rs` gave `kFx2Type` 7 the words of type 6, and the law stage gave type 3 the stereo flag of type 2. Both came from captures that only showed changed words.

## Higher Goal
Native core matches the firmware, the oracle is the reference.

## Acceptance Criteria
- [x] ARM words of types 3 and 7 on organ, piano and synth units (`tools/fx_mod2_variation.py words`)
- [x] Port behind a default-off switch, oracle null (`tools/fx_mod2_variation.py null`)
- [x] Spec, research note, decision record, roadmap

## Out of Scope
Default flip, hardware clips, the delay feedback `VIBE` (PR 1244), per-unit words.

## Summary of Changes
`FirmwareFx::mod2_variation_words` (`--fx-mod2-variation-words`), `docs/research/fx-mod2-variations.md`.
