---
# ns4-v0lx
title: 'Organ level against the firmware oracle: Vox lane exact, census at a settled swell'
status: completed
type: task
priority: normal
created_at: 2026-12-21T02:00:00Z
updated_at: 2026-12-26T03:00:00Z
---

## Context
Vox level word and the LLE host 10.4 dB under the Vox clip (OQ24, audio-remaining rows 3, 9, 25). Items 2 to 4 of the brief (Pipe weight scale, Farfisa state, percussion consumer) stay open.

## Higher Goal
Native core matches the firmware; the LLE is the oracle.

## Acceptance Criteria
- [x] Native chain compared with the LLE lane on Vox programs at a settled swell, commands recorded
- [x] Census tool fixed (run length, stale WAV, plain run), tests added
- [x] Percussion consumer (2026-12-23: [organ-percussion-consumer](../../docs/research/organ-percussion-consumer.md), processor stage in PR #1186)
- [x] Pipe weight scale and Farfisa state (follow-ups of the note; partial: [organ-farfisa-register-words](../../docs/research/organ-farfisa-register-words.md), PR #1028)

## Out of Scope
Default audio changes; hardware clips.

## Summary of Changes
`docs/research/organ-level-firmware-oracle.md` (+ data json), D374, `tools/organ_level_census.py` (+ tests), ROADMAP line.

2026-12-26 sweep: last criterion met after the note. Pipe weight scale: the ARM posts `d7 * 2032 * 2^-23` ([organ-pipe-b3-chain](../../docs/research/organ-pipe-b3-chain.md), PR #1394, test `the_pipe_velocity_switch_scales_pipe_layers_only` in `organ/output_level.rs`; on by default since D1486). Farfisa state: the writer of the processor words is found and the law is ported ([organ-farfisa-tab-law](../../docs/research/organ-farfisa-tab-law.md), PR #1578, test `the_law_reproduces_the_captured_arm_words` in `organ/farfisa_tabs.rs`). Small level residuals are recorded in those two notes; hardware clips were out of scope.
