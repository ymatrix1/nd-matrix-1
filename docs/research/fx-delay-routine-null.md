# The engine delay against the whole firmware routine: an end to end null

- **Checked date:** 2026-12-23
- **Sources:** the port `FwDelay` of routine `0x1206B0` (held to the `sharc-fx` oracle by `fw_delay::tests`, [fx-routine-models](fx-routine-models.md) s3), the ARM words of [fx-delay-line](fx-delay-line.md) s1 and [fx-delay-feedback-words](fx-delay-feedback-words.md). No firmware data is needed to run it.
- **Question:** with its firmware switches on, does the engine delay null against the routine as a whole, `kDlyFbkFilt` and ping-pong included?

## 1. Method

`cargo test -p nord-core --lib delay_routine_null -- --nocapture` (`fx/tests_delay_routine_null.rs`). Both run at the piano unit's rate (43,402.34 Hz) on a 300 frame noise burst, 4,400 frames, first echo at 542 frames, `kDlyMix` 64. Digital mode, so the ARM's words leave no waveshaper and an identity damping filter. The reference has its own ring of packed words with a tap of `D - 2` frames: the routine writes a send one call after it makes it. Engine switches: `delay_laws`, `delay_line`, `delay_fb_filter`, `delay_fb_unit_rate`, `delay_ping_pong`. The number is the level of engine minus routine against the routine's wet signal.

## 2. Result

| Case | Without `delay_loop_latency` | With it |
|---|---|---|
| Feedback 0, straight matrix (one echo) | -43.6 to -43.8 dB | the same |
| All 24 cases (4 filters, both matrices, feedback 0 / 0.3 / 0.8) | +1.7 to -43.8 dB | **-32.5 to -43.8 dB** |

Without the switch the first echo nulls and repeat `k` nulls only against the routine moved `2 (k - 1)` frames: **the routine's repeats follow every `D + 2` frames, the engine's every `D`.** The cause is that `0x1206B0` makes its sends from the taps of the previous call. VERIFIED (the port, and the null).

## 3. Scope

- The piano routine `0x1206B0` only. The synth routine `0x1208AF` runs two blocks a call and the organ routine `0x1208D9` was not nulled either (their level stage is [fx-delay-line](fx-delay-line.md) s5), so the switch acts on the piano unit only.
- At 48 kHz the two frames are 2.21 host frames, read with 4 point Lagrange: -0.3 dB at 10 kHz and -1.3 dB at 15 kHz a repeat. The null is at the unit rate, where the read is exact.
- Static words: smoothers, time changes and Analog mode are not exercised.
- Parameter grid, not the factory programs one by one.
- The residual left (-32 to -44 dB) was not decomposed.
- No hardware recording. Two frames are 46 microseconds a repeat.

## Implications

- The "FwDelay as a whole routine" leftover is closed by parts plus this switch: `--fx-delay-loop-latency`, with `--fx-delay-ping-pong` and `--fx-delay-line`.

## Follow-ups

1. Done: the loop length of `0x1208AF` and `0x1208D9` ([fx-delay-loop-units](fx-delay-loop-units.md)).
