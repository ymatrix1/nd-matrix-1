# Default reverb follows the firmware (D357)

- **Checked:** 2026-12-21.
- **Sources:** PR #1000 note `lle-reverb-compare.md` (firmware oracle vs native FDN, impulse / chord / burst at 48 kHz), `fx/fw_rvbm.rs` (`FwReverbMulti`, word for word equal to the sharc-fx oracle, `tests_fw_rvbm_golden.rs`, `tests_fw_rvbm_long.rs`), `crates/nord-tools/src/reverb_default_check.rs` and `bin/reverb_default_ab.rs` (this change), [fx-defaults-flip](fx-defaults-flip.md) (boot word `kRvbAmt` 38, D308), [lle-program-reverb](lle-program-reverb.md) s6 (D349). No hardware reverb tail clip exists locally.
- **Question:** The owner decided on 2026-12-21 that the native reverb follows the firmware. What is the smallest change that makes the default render do that, and does it pass the D22 / D136 guard?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. What was wrong with the default

The default chain (`FirmwareFx::PARITY`, D173) had both reverb ports off, so every program ran the engine FDN (`reverb.rs`: 4 delays `[1399, 1747, 2113, 2551]`, one-pole damping) instead of the firmware routines. PR #1000 measured the gap (impulse, mix 1.0, 48 kHz): Hall / Cathedral tail 3.4 s / 8.0 s damped against a flat 1.2 s, first echo 2.4 to 4.8 times too early, wet 7.5 to 9.7 dB too loud at mix 1.0 and 15.0 to 15.7 dB at mix 0.299, stereo width 0.75 against 0.87 to 1.00.

`FwReverbMulti` already covers every type (`TYPES = [2..=11]`, Booth 2/3, Room 4/5, Stage 6/7, Hall 8/9, Cathedral 10/11, colours Normal / Dark / Bright; type 6 on the words derived from type 7) and `FwReverb` the Spring types 0 and 1, so nothing was missing in the routines. Two things were missing in the chain:

| Gap | Evidence | Change |
|---|---|---|
| Ports off by default | `FirmwareFx::DEFAULT = PARITY` | `DEFAULT = ALL`; `--legacy-reverb` (alias `--engine-reverb`) restores PARITY |
| The routine ran once per 48 kHz host frame, not per DSP frame of `F = 43,402.34 Hz` | first echo of Hall 180.0 ms against 199.0 ms of the oracle in real seconds, T60 1.20 s against 1.33 s (ratio 1.106) | a second `RateMatch` (`fw_rate_match_rvb`) around `FwReverb` / `FwReverbMulti`, switched with `set_fx_rate_match` (`--legacy-fx-rate`) |
| Bare layer starts at `reverb_mix = 0.15` | ARM boot word `kRvbAmt` 38 = 0.29921 (VERIFIED, D308) | `LayerFxChain::new` uses `38 / 127` |

The delays of the routine are in DSP frames (line lengths from the firmware), so the rate match is a requirement for the stated tolerances: without it the first echo is 9.6 % early.

## 2. Measured against the oracle (`reverb_default_ab`)

`cargo run --release -p nord-tools --bin reverb_default_ab -- --mix 1.0` renders the unit impulse (`2^18` frames) through the default chain (host 48 kHz), through `--legacy-reverb` and through `FwReverbMulti` at `F`, wet part from frame 400. Mix 1.0 is `kRvbAmt` 127 (dry word 0).

| Type | Path | T60 (s) | bands 60-250 / 250-500 / 500-1k / 1-2k / 2-4k / 4-8k (s) | echo (ms) | wet (dB) | width |
|---|---|---:|---|---:|---:|---:|
| Booth | default | 0.61 | 0.64 0.66 0.59 0.61 0.61 0.60 | 90.4 | -20.0 | 0.868 |
| Booth | oracle | 0.61 | 0.64 0.66 0.59 0.61 0.61 0.60 | 89.6 | -19.5 | 0.868 |
| Room | default | 0.83 | 0.76 0.88 0.81 0.79 0.81 0.80 | 113.9 | -18.1 | 0.961 |
| Room | oracle | 0.83 | 0.76 0.88 0.81 0.79 0.81 0.80 | 113.1 | -17.6 | 0.960 |
| Stage | default | 0.98 | 0.95 0.95 0.99 1.01 0.98 1.01 | 113.4 | -17.7 | 0.875 |
| Stage | oracle | 0.99 | 0.94 0.95 0.99 1.01 0.98 1.01 | 112.5 | -17.2 | 0.876 |
| Hall | default | 1.33 | 1.33 1.30 1.38 1.28 1.32 1.31 | 199.8 | -18.8 | 0.976 |
| Hall | oracle | 1.33 | 1.33 1.30 1.39 1.28 1.32 1.31 | 199.0 | -18.3 | 0.975 |
| Cathedral | default | 1.32 | 1.33 1.30 1.36 1.27 1.31 1.31 | 279.8 | -18.9 | 0.978 |
| Cathedral | oracle | 1.31 | 1.33 1.30 1.36 1.27 1.31 1.31 | 278.9 | -18.4 | 0.977 |
| Hall | `--legacy-reverb` | 3.44 | 4.64 4.50 3.96 3.17 2.05 1.09 | 59.9 | -10.5 | 0.754 |
| Cathedral | `--legacy-reverb` | 7.90 | 9.62 9.36 8.34 5.98 3.51 1.61 | 77.4 | -9.9 | 0.753 |

The variation types (3, 5, 7, 9, 11) match the same way (`reverb_default_check` tests all ten).

**Tolerances (proposed, EMPIRICAL margins of the converter and the 4-frame latency):** T60 within 10 % (whole and per band, 15 % per band), first echo within 5 %, wet level within 1 dB, width within 0.08. Measured worst case over the 10 types (rounded table values): T60 1.1 %, echo 1.0 %, wet 0.5 dB, width 0.003. The legacy FDN misses T60 by 160 % (Hall) and 500 % (Cathedral) and the echo by 70 % to 72 %.

At the bare-layer amount (`mix = 0.29921`, `kRvbAmt` 38) the default wet is -34.1 to -36.4 dB against -20.0 to -22.5 dB of the old FDN: the 14 to 15 dB gap of PR #1000 is now the firmware's own law (`x^2 (2 - x)`, `fw_map::reverb_send`), not a mismatch. Listening pairs (chord, 0.5 s gate, mix 0.299, one per type, old and new default) are in `C:\tmp\reverb-default-listen` (not committed).

## 3. What the oracle comparison does and does not show

- `FwReverbMulti` is word for word equal to the sharc-fx oracle (the LLE's SHARC core) on 18 golden cases and 30,000 call runs; the default now runs that routine, so T60, echo, level and width equal the routine's up to the rate converter (kernel ripple, 0.5 dB in the wet energy).
- A direct LLE render of the same impulse was **not** made: the LLE takes the host impulse only through the piano key path (`pno-key`), whose input is not a unit impulse. PR #1000's LLE rows (`NS4_LLE_BOOT_POOLS=1`: tail rises 12.65 dB over control on Hall, width 1.43 and negative correlation) agree in sign and ordering with the oracle but were measured on a piano note, so they are cited, not reproduced.
- The model-to-type map and `kRvbAmt` between the captured points stay ASSUMED ([fx-reverb-leslie](fx-reverb-leslie.md) s14). No hardware clip of an isolated Cathedral tail exists; the earlier listening verdict (engine FDN better on White Grand Cathedral 3) is superseded by the owner decision of 2026-12-21.

## Implications

- Every program with a reverb now renders the firmware tail: shorter (about 1.3 s instead of 3.4 / 8 s on Hall / Cathedral), later (first echo 100 to 280 ms), 15 dB quieter at the same knob and wider.
- `reverb_mix` of a bare layer is the boot word; programs overwrite it on load, so only bare layers move.
- Cost: one more `RateMatch` per layer chain and the routine on every reverb (`TD-14`, seven reverbs in Scene II).

## Follow-ups

- A hardware clip of an isolated Cathedral / Hall tail would close the last ASSUMED link (model-to-type map, level between the captured `kRvbAmt` points).
- Render-cost bench of seven firmware reverbs on the GUI path (`ns4 bench --gui`, TD-14).
