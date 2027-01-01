# The reverb runs as often as the firmware calls it

- **Checked:** 2026-12-26
- **Sources (local, never committed):** OS v1.66 update file (DSP and ARM images), the factory bank, `sharc-fx` (FX core 2 image), `lle_engine_run` with `NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1 NS4_LLE_FIR_ACCEL=1`. No hardware recording.
- **Question:** what does the native reverb need to ring as long as the firmware's (`ns4-atf2`, OQ21b)?

## 1. Answer

| Unit | Routine (multi-tap, Spring) | Frames per call | Stream rate | Native before |
|---|---|---:|---|---|
| Synth | `0x120FDB`, `0x12417E` | 4 | `2F` | 4 frames at `F`: half the calls |
| Piano | `0x1211C1`, `0x12435C` | 2 | `F` | the same 4-frame call: half the calls |

`F` = 43,402.34 Hz. Every unit calls its stage once per DSP pass (21,701 a second, VERIFIED, [fx-unit-rates](fx-unit-rates.md)). A `--wwatch` on the five FX core 1 reverb rows shows the core run once per pass on all five, the 4-frame filter states written on three rows (synth) only (VERIFIED, one run).

## 2. Synth layers against the LLE

Factory `Grand Pad`, synth layer A alone, note 60 velocity 64, off at tick 9,000, `kRvbType` delivered to the LLE and set in the program for the native core. `T60` is a line fit of 50 ms windows from 0.3 s after the release, down to -60 dB. EMPIRICAL, one deterministic run each.

| Type | LLE s | Native before s | Native now s |
|---:|---:|---:|---:|
| 0 | 3.64 | 4.12 | 3.66 |
| 1 | 5.82 | 5.83 | 5.75 |
| 2 | 0.63 | 1.06 | 0.60 |
| 3 | 0.60 | 1.07 | 0.58 |
| 4 | 0.94 | 1.65 | 1.00 |
| 5 | 0.98 | 1.65 | 1.01 |
| 6 | 2.90 | 4.31 | 2.92 |
| 7 | 2.79 | 4.54 | 2.90 |
| 8 | 4.30 | 7.42 | 4.32 |
| 9 | 4.53 | 8.06 | 4.78 |
| 10 | 9.97 | 15.38 | 10.38 |
| 11 | 12.53 | 15.61 | 11.51 |

Largest error: 8 % (type 11). Before: up to 82 %.

First echo was not measured separately: the tap times are in core calls, so they halve with the tail. The held level of the native synth layer is 9 to 12 dB above the LLE before and after, the known synth level gap ([absolute-level-tail-filter-vs-lle](absolute-level-tail-filter-vs-lle.md) s4).

**Recordings (not fitted to).** [web-recordings-piano-fx](web-recordings-piano-fx.md) s3, found independently, reads public demo tails of Stage chorale (type 7) synth layers at `T60` 1.4 to 2.6 s, where the old default rendered 3.7 to 4.8 s and an LLE at the default rate agreed with the old default. The LLE at the firmware rate (2.79 s) and the native core now (2.90 s) read in that range or just above it. EMPIRICAL; the demo programs were not re-rendered here.

## 3. The 2-frame piano routine

`0x1211C1` is the same core call on frames 0 and 1 with no fs/4 filter banks, then `out = in * c[-28] + wet`, times `c[42]`, `c[43]`. The core's output goes to the mix at register precision. `tests_fw_rvbm_piano.rs` reproduces the oracle on all ten types, every output word of 3,600 calls of impulse and noise (VERIFIED). The Spring 2-frame call mixes the core's output as the registers hold it ([fx-reverb-leslie](fx-reverb-leslie.md) s6), and `tests_fw_rvb_piano.rs` reproduces the oracle on 8 cases of 3000 calls. **Fixed 2027-01-01:** the 40-bit port had rounded that output to 32 bits first (397 of 12,000 words off by at most 1.5e-8; the default `f32` path is not affected).

## 4. Why the piano routine is opt-in

The LLE cannot judge it end to end:

- A piano-only program renders on the harness's ASSUMED routing with a unity post stage. Its dry note sounds again about 0.7 s after the key is released, effects off, so its `T60` (3.5 s dry) is not a reverb tail.
- Fitting `g * dry + s * routine(dry)` to the LLE wet output, the 4-frame routine leaves -19 dB of residual and the 2-frame one -12 to -17 dB (types 2, 4, 8, 10). Which FX row the harness feeds the piano to is not traced, so this decides nothing either way.
- `kRvbType` 6 delivered to the piano renders the dry signal.

So the switch `--fx-reverb-piano-routine` stays off. **2027-01-01:** judged on the same input in [fx-reverb-piano-lle](fx-reverb-piano-lle.md); it stays off pending the owner ([D2149](../decisions/D2149-piano-reverb-routine-stays-opt-in.md)).

## 5. Sweep

All 384 factory programs, `program_sweep` default mode, with and without `--legacy-reverb-call-rate` (run in chunks of 32 with `--skip` / `--limit`). Derived numbers, not committed audio.

| Measure | Before | Now |
|---|---:|---:|
| NaN or Inf | 0 | 0 |
| Silent | 0 | 0 |
| Peak above 1.0 | 0 | 0 |
| Frames the master bus clamped | 822 | 407 |

249 programs change. RMS moves 1 dB or more on 9 and 3 dB or more on none: from -2.64 dB (`Wormhole Organ`) to +1.40 dB (`Choral Pad`). Re-run after the dry path was taken out of the converters.

## Implications

- Synth layer tails halve by default. `--legacy-reverb-call-rate` restores the old renders.
- A synth reverb runs its core twice as often, so it costs more CPU (not measured; TD-14).
- The doubling of the synth input to `2F` is a design choice (16-tap half-band, ASSUMED); the firmware's synth voices are already at `2F`. Only the wet signal is converted: the routine's dry part (input times dry gain) is subtracted at `2F` and added at `F`, so the dry impulse keeps frame 4 and its level (`the_dry_signal_skips_the_converters_and_keeps_its_place_and_level`). The wet signal picks up the converters' delay, about 13 frames (0.3 ms).

## Follow-ups

1. A piano oracle on the firmware routing with a working release (bean `ns4-fsp1`), then judge `--fx-reverb-piano-routine`.
2. Organ layers: which reverb routine their audio meets is not measured.
3. The GLOBAL reverb keeps the old rate; trace the firmware's GLOBAL row ([reverb-global-cell](reverb-global-cell.md)).

## Reproduce

```bash
python3 tools/fx_rvbmulti.py golden-piano SRAM/core2_sram.bin --calls 3600
cargo run --release -p nord-tools --bin lle_layer_solo -- BK.ns4b "Program/Bank A/Grand Pad.ns4p" W --ticks 96000 --event 1500:on:60:64 --event 9000:off:60
```

The LLE side is `lle_full_census.run_oracle` on the `syn_a` row of `W/index.jsonl` with `reverb_type` set to each type.
