### D1481. The organ release comes from the DSP delay stages, not from a release constant

- **Status:** accepted.
- **Decided by:** organ release task (bean `ns4-fso1`).
- **Context:** In the LLE comparison the organ sounds after note off and the default native one does not ([organ-release-tail](../research/organ-release-tail.md)).
- **Decision:** Add no release constant to the native key weights. The release is reproduced by the existing opt-ins that carry the firmware's delay memory: `--leslie firmware` (with `NS4_LESLIE_TAIL` for the cabinet tables) and `--b3-processor on` (Farfisa: `--tone-source farfisawheels --farfisa-processor on`). No default changes.
- **Why:** With them the census tail gap over 23 organ programs goes from -27 dB (median) to 0 dB and the decay shape follows. A constant would be fitted to the measurement.
- **Alternatives:** Lengthen the 2 ms weight ramp (rejected: fitted, and the ARM does not do it); add a native reverberant tail (rejected: no firmware source for it).
- **Impact:** Test `tests/organ_release_tail.rs`, tool `tools/lle_release_env.py`, organ spec 3.6. Default render unchanged.
