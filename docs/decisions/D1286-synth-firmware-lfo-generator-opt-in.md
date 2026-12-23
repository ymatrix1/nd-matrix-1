### D1286. The firmware's Synth LFO generator is ported behind an opt-in switch

- **Status:** proposed 2026-12-23 (decided when the PR is merged)
- **Decided by:** the task asked for default-off switches verified against the firmware; the merge decides, and the owner decides any default flip.
- **Context:** The engine's LFO used analytic waves (triangle a quarter cycle apart), a sine hash for S&H, no smoothing, and ignored the program's Master Clock sync ([synth-lfo-law](../research/synth-lfo-law.md)).
- **Decision:** `--synth-fw-lfo-gen` (`SynthLayer::fw_lfo_gen`, off) runs the firmware's wave phases, S&H generator, smoother and the 17 clock divisions ([synth-engine](../specs/synth-engine.md) s5.1). One switch covers the four.
- **Why:** All four are verified against the oracles or the ARM harness and belong to one generator. They change the sound of factory programs, so they stay off until a default flip is approved (D22).
- **Alternatives:** A switch per item (rejected: more flags, no case for mixing them). Per-voice LFO phases (rejected: the firmware keeps one phase per layer). Change the arpeggiator's ten-entry division list to the LFO's 17 (rejected: a different firmware table).
- **Impact:** `synth/fw_lfo.rs`, `synth/perf.rs`, `synth_params.rs`, `synth_morph_fields.rs`, `engine/`, `render_opts.rs`, `sweep_flags.rs`, `tools/synth_lfo_law.py`. Sound Init now keeps every run switch, as Layer Init does (before, it rebuilt the layer with none). The default render is unchanged; a default layer after Sound Init now keeps the switches the engine set. Open: phase reset on key or program load.
