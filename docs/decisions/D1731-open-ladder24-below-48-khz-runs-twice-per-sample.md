### D1731. A Ladder24 open past a 44.1 kHz host's ceiling can run twice per sample (opt-in)

- **Status:** accepted as opt-in 2026-12-27. Follows D1600, and keeps its default.
- **Decided by:** the orchestrating session. It first turned the path on by default under the owner's delegation ("You can decide" (translated from Portuguese)), as relayed on 2026-12-26; review then measured a step at the threshold, so the default stays the single step until the transition is continuous.
- **Context:** F "ScissorSplit Whl" read -3.0 dB at 44.1 kHz against its own 48 kHz render ([host-rate-census](../research/host-rate-census.md) section 7). Its Ladder24 cutoff is above the 21.6 kHz ceiling of a 44.1 kHz host, below the 23.5 kHz of a 48 kHz one.
- **Decision:** `--synth-ladder-oversample`: when the cutoff is above `0.49 fs` and `fs < 48000`, the ladder takes the coefficients of `2 fs` and steps twice per host sample (input held, second output kept). Off by default; off is the single step, bit for bit. Hosts at 48 kHz and above never take the path.
- **Why:** the hardware has one rate, so a sound that depends on the host rate is wrong (D1600). Of 165 synth and mixed programs at 44.1 kHz, 8 change with the switch and ScissorSplit Whl goes to -1.2 dB. It is not the default because the response jumps where the path switches on. Sine through the ladder, level in dB relative to the input:

| resonance, tone | 44.1k at 21,600 Hz | 44.1k at 21,620 Hz | 48k at both |
|---|---:|---:|---:|
| 0, 12 kHz | -12.8 | -7.2 | -11.3 |
| 0.3, 8 kHz | -1.1 | -5.8 | -1.9 |
| 0.3, 12 kHz | -9.9 | -2.8 | -7.4 |
| 0.5, 8 kHz | -2.3 | -8.8 | -3.9 |

  An envelope, LFO or knob crossing 21.6 kHz would step.
- **Alternatives:** on by default with a legacy opt-out (rejected: the step above); oversample every Ladder24 below 48 kHz (rejected: moves 21 programs, some bands by 1.8 dB further from 48 kHz); a windowed sinc converter around the ladder (rejected: latency and cost for one program).
- **Impact:** default renders are unchanged. With the switch the ladder costs twice as much from `0.45 fs` up (see the update below; before it, past the host's ceiling). The held input is an ASSUMED converter shape. Code: `synth/fw_filter.rs`, `synth/fw_ladder.rs`, `synth/fw_coef_memo.rs`, `render_opts.rs`, `nord-tools` (`sweep_flags`), `nord-gui` presets. Spec: [synth-engine](../specs/synth-engine.md) 4.1.
- **Update 2026-12-29 (pull request 1995):** the step is replaced by a continuous path: over `(0.45..0.49) fs` one ladder splits each sample into two unequal sub-steps (`synth/fw_ladder_os.rs`, [synth-engine](../specs/synth-engine.md) 4.1). The table above describes the earlier threshold form. Unequal sub-steps lose loop gain, which stopped the self oscillation inside the band (resonance 0.7 and 0.75), so both sub-steps scale `kf` by up to `1 + FW_LADDER_OS_KF_BOOST` (0.13, EMPIRICAL) in mid-band, from resonance 0.5 up to 0.7. The ladder costs 2x from `0.45 fs`, and inside the band the coefficients cost about 226 ns against 90 when the inputs change every sample (review measurement). A resonance rise inside the band remains (12 kHz, resonance 0.5: +1.9 dB), and the switch stays opt-in until the D22 guard numbers are measured. The 165 program re-run of [host-rate-census](../research/host-rate-census.md) section 7 was not repeated.
