### D2028. Synth and organ delay loop latency is on by default

- **Status:** accepted
- **Decided by:** agent, under the owner's standing approval [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md), which applies only if the review of pull request 2028 passes. No case by case owner approval.
- **Context:** [D1522](D1522-delay-loop-latency-other-units.md) kept `--fx-delay-loop-latency-units` off by default until checked against the full LLE. Both `0x1208D9` (organ, one block per call at `F`) and `0x1208AF` (synth, two blocks per call at `2F`) were checked on the single-routine oracle earlier ([fx-delay-loop-units](../research/fx-delay-loop-units.md)), while the piano twin has been default since [D1467](D1467-the-native-default-follows-the-firmware-flip-batch-2.md).
- **Decision:** `FirmwareFx::delay_loop_latency_units` is on by default (`FirmwareFx::ALL` and `render_opts_batch2.rs`). `--legacy-delay-loop-latency-units` (also covered by `--legacy-fx-ports` and `--legacy-all`) opts out; `--fx-delay-loop-latency-units` remains accepted.
- **Why:** `tools/lle_delay_loop_lag.py` verifies both routines on the ARM-booted full LLE at the firmware FX pass rate (`NS4_LLE_FX_FW_RATE=1`): organ (`Vintage Vox J3`, `pno1:0xC2F5A`) adds `extra_frames = [2, 2, 2]` at `tap = 40` and `[2, 2]` at `tap = 80`; synth (`B3 Jazz Split`, `fx1:0xB63FE`) sends block 0's tap on block 1 (1 block = 2 frames at `2F`). The 17-clip guard (`tools/synth_validate.py`) stays flat: all 17 clips mean score gain `3.00 -> 3.00` (13 better, 1 pre-existing over the bar), holdout 11 clips `3.34 -> 3.34` (9 better, 0 over the bar, `pass`).
- **Alternatives:** Keep `delay_loop_latency_units` opt-in (rejected: full-LLE proof holds, legacy opt-out exists, guard is flat); merge it into `delay_loop_latency` (rejected: separate opt-outs keep piano and synth/organ independently toggleable).
- **Impact:** Default renders of programs with a synth or organ delay shift each repeat by 2 frames at the unit's own rate (23.04 us synth, 46.08 us organ). Supersedes D1522 on the default state. Specs: [effects-and-routing](../specs/effects-and-routing.md).
- **D2026 conditions:**

| # | Condition | State |
|---|---|---|
| 1 | Algorithm and mapping `VERIFIED` | Lag of `0x1208D9` / `0x1208AF` on the oracle. It is a property of the routine; no preset value maps into it |
| 2 | Committed LLE check | `tools/lle_delay_loop_lag.py` |
| 3 | Legacy opt-out | `--legacy-delay-loop-latency-units` |
| 4 | `render_hash`, 384 program sweep, 17 clip guard | `render_hash` unchanged, SHA-256 `4fc15593baf1524a37765b8feeb6af50f80e7ecffcb9cef7ba27249f4fcc24d7`. Sweep and guard: [fx-delay-loop-units](../research/fx-delay-loop-units.md) s4 and s5 |
| 5 | Nothing worse without an explanation | The only difference is the lag the firmware has. Two guard scores rise by 0.01 and 0.02 (s4). Programs were not compared one by one with the LLE |
