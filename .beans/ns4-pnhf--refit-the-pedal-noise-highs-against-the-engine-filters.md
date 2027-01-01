---
# ns4-pnhf
title: Refit the fitted pedal noise highs against the engine's filter levels
status: todo
type: task
priority: low
created_at: 2026-12-31T00:00:00Z
updated_at: 2026-12-31T00:00:00Z
---

## Context

PR 1763 (D1763). `band_templates` in `tools/pedal_noise_refine.py` normalises each noise band by the band pass and low pass together, so the templates are 1.4 dB (2.5 kHz band) and 6.9 dB (3.2 kHz band) louder than the engine plays them, and the table is that much short there. The owner also hears some highs missing and asked to leave it as it is for now and improve it later (2026-12-31, as relayed by the coordinating session).

## Higher Goal

The high end of the default pedal noise closer to the recording.

## Acceptance Criteria

- [ ] The refine templates are normalised as `model.band_noise` and the engine do, with a test comparing their power
- [ ] The table is refitted (`fit`, then `refine`; see `docs/research/piano-pedal-noise-compare.md` s5) and the golden and LLE bridge hashes re-recorded
- [ ] The owner hears the A/B and approves the change of sound

## Out of Scope

Noise above 3.2 kHz: the line recording holds only its floor there.

## Summary of Changes
