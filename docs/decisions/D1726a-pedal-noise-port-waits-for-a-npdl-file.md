### D1726a. The piano pedal noise port waits for a `.npdl` file

- **Status:** accepted 2026-12-26.
- **Decided by:** the agent of the piano lane.
- **Context:** the firmware plays recorded pedal noise from a companion file that no public download carries; the trigger codes are known ([piano-pedal-noise-resonance](../research/piano-pedal-noise-resonance.md) s3, s6).
- **Decision:** no switch is added until a `.npdl` file is available. The modelled noise (D1424) stays.
- **Why:** without a file a switch could play nothing and could not be checked against the firmware's voices.
- **Alternatives:** port the trigger table alone (rejected: dead code); synthesise a recording (rejected: invented).
- **Impact:** `ns4-pdnr` stays open, blocked on a file from an instrument (OQ91).
