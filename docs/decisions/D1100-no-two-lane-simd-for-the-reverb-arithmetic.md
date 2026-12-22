### D1100. No two-lane SIMD for the reverb arithmetic; the E40 rounding uses one carry

- **Status:** proposed.
- **Decided by:** pending (owner).
- **Context:** Issues #691 and #654: the firmware reverb is the main cost of heavy presets. About 40 to 50 % of one reverb call is the 40-bit arithmetic. `PEx` and `PEy` run the same operation, so two SIMD lanes looked promising.
- **Decision:** Keep the scalar arithmetic. Replace the compare chain of `round_exact` with `half - 1 + odd` and a mask.
- **Why:** Three SSE2 variants, all bit identical after testing, measured from no gain to 9 % slower ([fw-reverb-e40-lanes-691](../research/fw-reverb-e40-lanes-691.md)). The carry form is exact and removes 1.7 to 1.8 % of the instructions of `worst` and `typical`; no gain in block time is measurable.
- **Alternatives:** Keep the SSE2 lanes (rejected: slower once correct with zeros, and more code); AVX2 (not tried: needs runtime detection and does not remove the packing); lanes across racks (not prototyped, needs block processing).
- **Impact:** `fx/fw_ext40.rs`, `fx/fw_ext40/fast_tests.rs`. Output unchanged.
