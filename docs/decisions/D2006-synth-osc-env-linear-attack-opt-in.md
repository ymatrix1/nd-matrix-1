### D2006. The firmware's linear osc envelope attack is ported behind an opt-in switch

- **Status:** proposed
- **Decided by:** agent, from the task of bean `ns4-sawl`; the merge decides, and the owner decides any default flip.
- **Context:** The native osc envelope attack was an exponential approach that took about 7 times the displayed time. On the full machine it is a straight line to 1.0 at the displayed time ([synth-osc-env-attack](../research/synth-osc-env-attack.md)). The difference held the `SHAPE` saw stage near its octave on `Leaky Stabs II`.
- **Decision:** `--synth-osc-env-linear-attack` (`SynthLayer::osc_env_linear_attack`, off) plays the straight line. It is not part of `--legacy-all`.
- **Why:** The law is read on the full machine at five knob positions, but it moves default renders and the D22 hardware clips were not available to check them.
- **Alternatives:** On by default with a `--legacy-*` opt-out (rejected until the clip guard runs). Change the attack only under `--synth-fw-shape` (rejected: the law holds for Osc Ctrl, Env To Pitch and FM depth alike).
- **Impact:** `synth/render.rs`, `synth/mod.rs`, `render_opts.rs`, `sweep_flags.rs`, the firmware panel's engine copy. Default render unchanged.
