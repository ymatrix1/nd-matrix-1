### D1668. The firmware arpeggiator step law is the default

- **Status:** proposed
- **Decided by:** agent (the owner decides by merging the pull request)
- **Context:** [D1297](D1297-arp-step-law-opt-in.md) kept the ARM's Arp / Poly step selector opt-in. With patterns starting on the first grid point ([D1655](D1655-gate-pattern-starts-at-time-0.md)) it was compared with the LLE ([arp-step-law-default](../research/arp-step-law-default.md)).
- **Decision:** on by default. `--legacy-synth-arp-step-law`, `--legacy-arp` and `--legacy-all` turn it off.
- **Why:** the selector is verified on the ARM; median rhythm correlation over 29 factory programs goes from 0.14 to 0.42, 20 better and 3 worse.
- **Alternatives:** stay opt-in; wait for the late key window of pull request 1568.
- **Impact:** every factory arpeggio renders differently; RANGE uses the ARM detents on every path. No hardware comparison.
