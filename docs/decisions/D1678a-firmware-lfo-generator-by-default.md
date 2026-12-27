### D1678a. The firmware LFO generator is the default

- **Status:** accepted 2026-12-27 (merged after review under the standing approval below)
- **Decided by:** task from the coordinating session (defaults may change when validated against the firmware or the LLE); the merge is the owner's approval that D1286 asked for. Standing approval, quoted in [orchestration-notes](../research/orchestration-notes-2026-12.md): "you can go on flipping what is validated against firmware" (translated from Portuguese).
- **Context:** `--synth-fw-lfo-gen` was opt-in ([D1286](D1286-synth-firmware-lfo-generator-opt-in.md)). Factory A:36 needs it ([factory-bug-programs-vs-lle-w14](../research/factory-bug-programs-vs-lle-w14.md)).
- **Decision:** `SynthLayer::fw_lfo_gen` on by default, and a new layer starts where a program load puts the phase. `--legacy-synth-fw-lfo-gen` (also `--legacy-all`) restores the engine's waves.
- **Why:** waves, S&H, smoother and divisions are VERIFIED against the oracles and the ARM. On the 98 factory programs it changes, the engine is closer to the LLE ([fw-lfo-gen-default](../research/fw-lfo-gen-default.md)): long note 13 better, 4 worse, none severe; short note 20 better, 8 worse, 2 severe.
- **Alternatives:** keep it opt-in (rejected: the default LFO starts at the other end of its swing, 24 dB of colour on the A:36 FM layer). Flip `--synth-p oracle-rows` with it (rejected: hardware clips, owner decision).
- **Impact:** `synth/mod.rs`, `render_opts.rs`, `render_opts_flips.rs`; spec `synth-engine.md` s5.1. 98 of 384 factory programs render differently; with the opt-out the sweep equals the previous default on 384 of 384. Turning the generator off now also sets the LFO phase to 0. The smoother's rate stays ASSUMED. No hardware clip was scored.
