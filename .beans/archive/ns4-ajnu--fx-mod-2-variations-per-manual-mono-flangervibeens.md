---
# ns4-ajnu
title: 'FX: Mod 2 variations per manual (mono Flanger/Vibe/Ensemble, Chorus variation, Ensemble 3-line, Spin)'
status: completed
type: task
created_at: 2026-11-12T03:26:34Z
updated_at: 2026-12-26T08:00:00Z
parent: ns4-trkb
---

## Context
Manual p.50: variation of FLANGER/VIBE/ENS = mono; CHORUS variation = vintage pedal; ENS = three cross-connected modulated delay lines; SPIN = neutral rotary motion, variation shifts treble to lower frequencies. Today Ensemble renders as Chorus and Spin as Vibe (ASSUMED), variation bit unused.

## Acceptance Criteria
- [x] Mod2Type::Ensemble and Spin with variation flag
- [x] Mono vs stereo versions distinguishable in tests (L/R coherence)
- [x] Tagged constants

## Progress 2026-11-18
The firmware ports for these FX exist (opt-in `FirmwareFx`). The ranked-distance evidence for flipping them (D163, `docs/research/program-ranking-fx.md`): `FirmwareFx::PARITY` takes the 384-program mean score from 5.35 to 1.66; default flip proposed, owner decision pending.

2026-12-23: the Mod 2 firmware port is the default (`FirmwareFx::ALL`, D163, D410), so "default flip proposed" in the 2026-11-18 progress line is stale. Mono against stereo is tested for Flanger (`fx/modulation.rs` `mono_flanger_variation_gives_identical_lfo_in_both_channels`) and Ensemble (`fx/mod2_spin.rs` `ensemble_has_three_taps_and_variation_is_mono`, engine model). Remaining: an L / R test for Vibe VARIATION.

2026-12-26 sweep: left: an L / R test that Vibe VARIATION is mono (engine model and firmware `FwVibeStage`); `mod2_variation_changes_chorus_flanger_vibe_and_phaser` only shows that the output differs.

## Summary of Changes
Flanger, Ensemble and Vibe VARIATION have L / R tests. The Vibe ones are `fx::modulation::tests::mono_vibe_variation_gives_identical_lfo_in_both_channels` (engine model) and `fx::fw_vibe_stage::tests::the_variation_treats_both_channels_alike` (firmware stage). Both passed without a code fix.
