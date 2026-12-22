# Firmware reverb arithmetic: two SIMD lanes do not pay, a shorter rounding saves a little (issue #691)

- **Checked:** 2026-12-22, `main` @ `8d0ed3bc`, 4 vCPU Intel Xeon x86_64 container, rustc 1.97, release build.
- **Sources:** `valgrind --tool=callgrind` on `ns4 bench`; a scratch crate (not committed) timing `FwReverbMulti` and `FwReverbMultiF32` `process_block4` on noise; `ns4 bench` pairs pinned to one core.
- **Question:** The follow-up of [simd-eval-691](simd-eval-691.md): does two-lane `E40` arithmetic make the firmware reverb cheaper without changing a bit?

## 1. Where the time goes

- The `worst` and `typical` scenarios run the multi-tap reverb (`ReverbMulti`, `fw_rvbm*.rs`, on the register machine of `fw_leslie_core.rs`). `fw_reverb.rs` (Spring) is not in them, and `fw_pe40.rs` belongs to the chorus, not to a reverb.
- One 4 frame call costs about 3.1 to 3.9 µs on `E40` registers and 1.9 to 2.1 µs on `f32` registers.
- With `E40::add` / `sub` / `mul` replaced by bare `f64` operations (not bit exact, measurement only), the call costs 1.8 to 1.9 µs, the same as `f32`. So rounding to 32 bits, the flush and the special cases are 40 to 50 % of the reverb; the register machine is the rest.
- About a fifth to a quarter of the register pairs in steady state have a zero operand.

## 2. Two SSE2 lanes: tried, not adopted

`Fp::add2` / `sub2` / `mul2` with an SSE2 override for `E40`, safe baseline instructions, no detection, bit identical to the scalar operations in a differential test.

| Variant | Reverb call against scalar |
|---|---|
| round by adding and subtracting a scaled power of two, flush as a mask | within noise (paired ratio 0.96 to 0.98, the unchanged `f32` path 0.96 to 0.98) |
| integer rounding in the vector register, zero operands fall back to scalar | within noise (0.96 to 1.02) |
| the same with zero operands kept on the vector path | **5 to 9 % slower** (1.05, 1.09; `f32` 0.98, 0.99) |

The out-of-order core already runs the two scalar lanes side by side, and each `E40` sits in its own tagged register slot (`V<F>`), so a pair has to be packed and unpacked around every operation. NEON was not tried.

A first version looked 10 to 18 % faster. It never detected product ties (`movemask_pd` reads the high dword, the compare set the low one), so it was wrong and the figure does not hold. The bench hashes did not show the error; the differential test did.

## 3. Adopted: round with one carry

`round_exact` added a compare chain (`low > half or (low == half and odd)`). It now adds `half - 1 + odd` and masks, which carries in exactly the same cases. Every `E40` add and most products pass through it, in the reverbs and in the Leslie. `fw_ext40::fast_tests::the_carry_rounding_equals_the_compare_rounding` compares old and new on tails around the tie, carries into the exponent, zeros, the flush limit, saturated and non-finite patterns.

The hashes of `worst`, `typical`, `idle`, `release`, `worst-fw-chorus` and `worst-fw-spin` and the `render_hash` output equal `main`. Instructions, `ns4 bench --blocks 200 --warmup 100` (the other three scenarios were not counted):

| Scenario | before | after |
|---|---|---|
| worst | 9.633 G | 9.468 G (-1.7 %) |
| typical | 4.341 G | 4.261 G (-1.8 %) |
| idle | 4.670 G | 4.665 G (-0.1 %) |

Time per block, `--blocks 600`, 20 alternating pairs pinned to one core. The median columns are each binary's median; the ratio is the median of the per pair ratios (after / before) with its quartiles:

| Scenario | | before, ms | after, ms | ratio (quartiles) |
|---|---|---|---|---|
| worst | mean | 4.072 | 3.970 | 0.982 (0.942 to 1.018) |
| worst | p99 | 5.015 | 4.867 | 1.021 (0.966 to 1.076) |
| typical | mean | 1.722 | 1.801 | 0.973 (0.903 to 1.017) |
| typical | p99 | 2.362 | 2.288 | 0.965 (0.897 to 1.009) |
| idle | mean | 1.787 | 1.811 | 1.013 (0.976 to 1.063) |
| idle | p99 | 2.264 | 2.401 | 1.026 (0.979 to 1.091) |

**No gain in block time is measurable.** On the reverb call alone (30 pairs, best of 200 windows each) the paired ratio was 0.986 and 0.969 for types 4 and 9, against 0.999 and 1.004 for the unchanged `f32` path.

## Implications

- The arithmetic is not the lever it looked like: the rounding sits on the dependency chain of recursive filters, and packing it into lanes does not shorten the chain.
- The bare `f64` figure is the ceiling for any arithmetic change on this machine: about 1.6x on the reverb call.

## Follow-ups

- Lanes across the seven racks (one rack per lane, registers stored as arrays per lane) would avoid the packing. It needs block processing from the engine and a different generated executor; not prototyped.
- Build settings (LTO, PGO) are measured elsewhere.
