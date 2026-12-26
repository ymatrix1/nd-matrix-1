# The loop length of the synth and organ delay routines

- **Checked date:** 2026-12-24
- **Sources:** `sharc-fx` runs of `0x1208AF` (FX core 1 image) and `0x1208D9` (PNO image, core 1) through `tools/fx_delay_loop_lag.py`; [fx-delay-routine-null](fx-delay-routine-null.md) (piano); [fx-delay-line](fx-delay-line.md) s5 (the write of the sends).
- **Question:** like the piano routine, do the synth and organ routines send back the taps of an earlier block (OQ97)?

## 1. Method

Three calls on silent input, straight feedback words `ll = rr = 1`, the ring filled for the first call only. The only signal is that call's taps. The tool reports how many blocks later the same words reach the send buffer.

## 2. Result (VERIFIED, oracle)

| Routine | Blocks a call | Sends carry the taps of | Extra loop length |
|---|---|---|---|
| `0x1208D9` organ | 1 | the previous block (the previous call) | 2 frames at `F` |
| `0x1208AF` synth | 2 | the previous block (block 1 sends block 0 of the same call) | 2 frames at `2F` |

The sends are then written one call later, as on the piano unit ([fx-delay-line](fx-delay-line.md) s5), which the tap distance absorbs: the first echo is not late.

## Implications

`--fx-delay-loop-latency-units` (`FirmwareFx::delay_loop_latency_units`, off by default) delays the feedback of the synth and organ units by two frames of their own rate: 23 and 46 microseconds a repeat. `--fx-delay-loop-latency` stays piano only. Very low audible effect. The history read is at least one host frame: below a 43,403 Hz host rate the synth unit's lag is one host frame instead of 2 / 86,805 s (31 instead of 23 microseconds at 32 kHz).

## Follow-ups

- Neither routine is nulled as a whole against the engine, unlike the piano one.
- Not checked against the engine-level LLE (`lle_engine_run`), which runs the FX cores at half the firmware pass rate without `--fx-pass-rate` work (bean `ns4-fxpr`).
- No hardware recording.
