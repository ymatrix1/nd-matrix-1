### D1742. The LLE runs the FX cores at the firmware pass rate by default

- **Status:** accepted
- **Decided by:** the owner. Their words: "pode ir dando flip no q for validado contra firmware" (flip what is validated against the firmware). Applied here to the LLE oracle only, with an opt-out.
- **Context:** D1520 kept the firmware pass rate opt-in because some programs got worse. Three of them are traced: two hid part of a source gap at half rate, and one is the native `HP24`, an octave low on synth units ([lle-fx-defaults](../research/lle-fx-defaults.md)). The other worse programs and the longer tail gaps of [fx-fw-rate-census](../research/fx-fw-rate-census.md) s3 and s4 are not traced.
- **Decision:** with `--fx-routing firmware` the FX cores run at the firmware pass rate. `NS4_LLE_FX_FW_RATE=0` opts out. `lle_golden` keeps the half rate unless the variable asks, so no golden pin moves.
- **Why:** the call rate is VERIFIED from the firmware, and unit by unit the oracle at that rate agrees with the native port where the port has the right rate.
- **Alternatives:** keep opt-in (rejected: the default oracle is then wrong by an octave on synth effects); move `lle_golden` too (rejected: it is a regression harness and nothing is gained by new pins).
- **Impact:** every firmware routing oracle render with effects changes. Census stamps record the effective value. The 2:1 output step and the one tick timing between cores stay ASSUMED. Supersedes D1520.
