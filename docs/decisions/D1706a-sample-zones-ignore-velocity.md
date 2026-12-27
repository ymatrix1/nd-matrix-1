### D1706a. A sample note ignores the velocity ranges of the map

- **Status:** proposed 2026-12-26 (accepted when pull request 1706 is merged)
- **Decided by:** repo owner ("you can go on flipping what is validated against firmware" (translated from Portuguese)); the application to this switch is the implementing agent's.
- **Context:** the engine chose among map records by key velocity (audit G01), a rule marked ASSUMED. In the LLE the firmware ignores velocity and, of two records on a key, plays the later one ([sample-zone-selection](../research/sample-zone-selection.md)).
- **Decision:** on by default (`SynthLayer::sample_zone_fw`); `--legacy-sample-zone-select` and `--legacy-all` restore the velocity layer choice.
- **Why:** VERIFIED (LLE, three samples, patched records).
- **Alternatives:** keep velocity layers for samples from other tools (rejected: the synth layers only load `.nsmp4`, which the hardware plays this way); leave the old default (rejected: it contradicts the firmware).
- **Impact:** none on factory programs (no factory sample has velocity layers or two records on a key; the 384 program sweep with both switches moves only `Americana II`, a D1706 program). A user sample with overlapping records now plays the later one at every velocity. A key no record covers still takes the nearest root (ASSUMED, not run). No Dyn no longer changes the zone choice.
