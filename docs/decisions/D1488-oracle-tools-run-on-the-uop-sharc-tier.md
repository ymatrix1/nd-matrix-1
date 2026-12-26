### D1488. The LLE oracle tools run on the uop SHARC tier

- **Status:** proposed
- **Context:** `lle_engine_run` and `lle_golden` are slow. `uop` is 1.36x to 1.47x faster than `interp` on the whole machine with sound, with identical output on the runs listed in [lle-oracle-speed](../research/lle-oracle-speed.md) s1 to s3, not on every input.
- **Decision:** The scripts in `tools/` that run either binary pass `--sharc-tier uop` (`tools/lle_tiers.py`); `NS4_ORACLE_SHARC_TIER=interp` selects the reference. The ARM tier stays `baseline`. `lle_sensitivity.py` stays on `interp`.
- **Why:** Shorter runs with the same digests, WAVs, message dumps and pins. `sb` and `sb-native` showed no gain.
- **Alternatives:** Change the binaries' default (rejected: `interp` is the reference, and `lle_golden` pins are checked against it). Also pass `--arm-tier sb` (rejected: no gain).
- **Impact:** Faster tool runs. Saved renders record the tier, so an `interp` cross-check renders again instead of reusing a `uop` result. No Rust change, so no default audio change.
