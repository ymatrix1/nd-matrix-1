---
# ns4-tckn
title: Default reverb follows the firmware (D357)
status: in-progress
type: task
created_at: 2026-12-21T01:42:13Z
updated_at: 2026-12-21T01:42:13Z
parent: ns4-lle1
---

## Context
Owner decision 2026-12-21: the native reverb follows the firmware. PR #1000 ([lle-reverb-compare](docs/research/lle-reverb-compare.md), not merged) measured the default FDN against the firmware routines: tail 3.4 / 8.0 s against a flat 1.2 s on Hall / Cathedral, first echo 2.4 to 4.8 times early, wet 15 dB loud at `kRvbAmt` 38, narrower stereo. `FwReverbMulti` / `FwReverb` (opt-in `--firmware-reverb`) already render the routines word for word.

## Higher Goal
Make the core match the firmware and hardware, with the LLE (ARM + SHARC) as the oracle (epic `ns4-lle1`).

## Acceptance Criteria
- [ ] Default `FirmwareFx` has both reverb ports on; `--legacy-reverb` / `--engine-reverb` restore the engine FDN bit for bit.
- [ ] The reverb routine runs at the DSP frame rate (`F = 43,402.34 Hz`) behind a rate converter; `--legacy-fx-rate` opts out.
- [ ] Bare layer `reverb_mix` is the boot word `kRvbAmt` 38 / 127.
- [ ] Failing-first test: default chain within T60 10 %, first echo 5 %, wet 1 dB, width 0.08 of the oracle for the ten types; the legacy FDN misses them.
- [ ] D22 / D136 guard (17-clip `synth_validate` mean, 384 programs finite / silence / peak) run after the last edit and recorded.
- [ ] Spec, D357, OQ34, ROADMAP, research note updated; golden `render_hash` re-baselined (segments `engine`, `fx`).

## Out of Scope
Hardware tail clip; a direct LLE impulse render; real-time cost work (TD-14); organ / piano / synth engine changes.

## Summary of Changes
See PR (D357, [reverb-default-fw](docs/research/reverb-default-fw.md)).
