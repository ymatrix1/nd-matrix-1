### D1323. A negative Osc Env Amount on Osc Ctrl reads |a| (1 - L)

- **Status:** proposed 2026-12-23 (decided when the PR is merged)
- **Decided by:** task from the coordinating session of the repository owner's synth work; the merge decides.
- **Context:** `--synth-fw-osc-ctrl` ([D1273](D1273-synth-osc-ctrl-firmware-law-opt-in.md)) fed the envelope term as `a L` for both signs. The FM validation read `|a| (1 - L)` on the LLE for a negative amount. The earlier oracle probe had not sent strip word 24, which the ARM writes at every recall.
- **Decision:** the envelope term of both control words is `a L` for `a >= 0` and `|a| (1 - L)` for `a < 0`, scaled as a whole by `G / 128` with Osc Env velocity (`synth/fw_osc_ctrl.rs`, `env_term`).
- **Why:** the SHARC oracle gives these values with the ARM's words, at both signs and with velocity (`tools/synth_osc_ctrl_law.py`, worst error 7.8e-6; [synth-osc-ctrl-law](../research/synth-osc-ctrl-law.md) s1.1).
- **Alternatives:** a separate switch for the sign (rejected: it corrects the law the switch already claims). Change Env To Pitch in the same PR (rejected: the pitch stage was not checked).
- **Impact:** only renders with `--synth-fw-osc-ctrl` and a negative amount aimed at Osc Ctrl change (3 factory layers). Default render unchanged. Env To Pitch with a negative amount stays as it was and is unchecked.
