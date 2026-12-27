### D1326. `--synth-fw-env-law` stays opt-in after the full-sound LLE census

- **Status:** accepted 2026-12-23
- **Decided by:** the task of the parent session, under the owner's rule: flip only what is validated against the firmware (chat: "you can go on flipping what is validated against firmware" (translated from Portuguese)).
- **Context:** the census switch sweep (PR 1306) gave the law the best balance among the switches, with some programs worse ([synth-env-law-census](../research/synth-env-law-census.md)). D1302 already made it the default on Ladder24 layers.
- **Decision:** keep the law opt-in on the other filter models. No engine change. `--synth-fw-cutoff` with `--synth-stage3` is the combination to score on the D22 clips before any flip.
- **Why:** the semitone port matches the ORG core 2 trace, but alone the law removes 2 % of the excess against the LLE and makes 32 of 172 programs worse (re-measured after the #1317 oracle fix), mostly because the fitted cutoff factors stay on top of it. The owner's rule covers what the firmware validates, and here the full default path is not validated by the switch alone. It also failed the D22 clips before (D223).
- **Alternatives:** flip the law alone (rejected: the worse programs above). Flip `--synth-fw-cutoff` with stage 3 now (rejected: `--synth-fw-cutoff` fails the D22 clips and the combination has no clip score). Change the fitted factors to suit the law (rejected: constants are not tuned to clips).
- **Impact:** docs, `tools/synth_env_law_census.py` with tests, data CSVs. Default sound unchanged.
