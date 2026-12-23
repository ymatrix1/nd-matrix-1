### D1295. Program GLOBAL effects, KB Hold and pitch stick are decoded and applied opt-in

- **Status:** accepted.
- **Decided by:** implementation task.
- **Context:** the feature-gap census could not count global effects, the master compressor, pitch stick, KB Hold and KB zone because the program decoder did not read them. KB zone was already decoded (D73). The firmware has no master compressor program value.
- **Decision:** decode the three GLOBAL flags (read and written), KB Hold and the pitch stick switches (read only). The engine applies them behind `--program-fx-global` and `--program-performance`, both off by default. No master compressor field is added.
- **Why:** the decode is checked against the firmware recall ([program-globals](../research/program-globals.md), [program-performance](../research/program-performance.md)). The engine behaviour is not: the reverb-after-fader scale under Reverb GLOBAL is not traced (OQ94) and KB Hold latching is not compared. The global-reverb switch changes the render by -78 dB or less.
- **Alternatives:** apply by default (rejected: behaviour not validated against firmware or LLE); port the 2.5 / 3.25 sender cells with the reverb flag (rejected: what follows them is unknown).
- **Impact:** default renders unchanged; the decoded JSON gains `global.global_fx` and `global.performance`.
