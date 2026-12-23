### D1380. `--synth-fw-adr-law` puts no 0.5 floor on the filter envelope

- **Status:** proposed 2026-12-23 (decided when the PR is merged)
- **Decided by:** task from the coordinating session of the repository owner's synth work; the merge decides.
- **Context:** [D1153](D1153-adr-law-floor-stays-off-the-amp.md) kept the floor on the filter because the ORG oracle shows it reaching the cutoff tap. With the switch the filter never closed.
- **Decision:** the filter takes the oracle attack only; its decay record stops at 0, or 1 in Hold.
- **Why:** on the full emulated machine the cutoff returns to its base on two decay settings ([synth-filter-env-floor](../research/synth-filter-env-floor.md)).
- **Alternatives:** keep the floor (refuted by the full machine run). A second switch (no evidence for the variant).
- **Impact:** default renders unchanged. Renders with `--synth-fw-adr-law` close the filter further.
