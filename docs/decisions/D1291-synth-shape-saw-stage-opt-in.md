### D1291. The firmware's Shape saw stage is ported behind an opt-in switch

- **Status:** proposed 2026-12-23 (decided when the PR is merged)
- **Decided by:** the task asked for default-off switches verified against the firmware; the merge decides, and the owner decides any default flip.
- **Context:** SHAPE wave 1 played a plain saw, so Osc Ctrl did nothing ([synth-shape-saw](../research/synth-shape-saw.md)). The census also listed Shape triangle's shape word as fitted.
- **Decision:** `--synth-fw-shape` (`SynthLayer::fw_shape_waves`, off) plays stage `0x12169D` for Shape saw ([synth-engine](../specs/synth-engine.md) s4.3). With Unison on, it plays the firmware lanes of `--synth-stage-unison` without that switch. Shape triangle is left as it is.
- **Why:** The stage matches the oracle word for word. It changes the sound of factory programs, so it stays off until a default flip is approved (D22). The Shape triangle word already equals the knob, which is the firmware's.
- **Alternatives:** One oscillator per voice, as other stage waves do without `--synth-stage-unison` (rejected: the switch would take Unison away from programs that had it). Play it whenever `strip_stages` is on (rejected: changes the default render). A second switch for Shape triangle (rejected: nothing to switch).
- **Impact:** `synth/fw_stages/`, `synth/mod.rs`, `synth/render.rs`, `engine/layer_init.rs`, `render_opts.rs`, `sweep_flags.rs`, `tools/synth_wave_oracle.py`. Default render unchanged. No hardware recording compared.
