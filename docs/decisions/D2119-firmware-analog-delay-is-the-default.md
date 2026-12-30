### D2119. The firmware Analog delay is on by default, with the firmware ping-pong

- **Status:** accepted
- **Decided by:** agent, under the standing approval [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md); in force once the review of pull request 2119 passes.
- **Context:** [D1177](D1177-delay-analog-mode-from-firmware-words.md) kept `--fx-delay-analog` opt-in: the law was fitted and the input scale assumed. [D1314a](D1314a-every-verified-switch-is-the-default.md) also kept the ping-pong matrix off the Analog delay, because the old `tanh` drive had no known place in the crossed loop.
- **Decision:** `FirmwareFx::delay_analog_fw` is on by default. With it, an Analog ping-pong delay takes the firmware send matrix (organ units still do not). `--legacy-delay-analog` (and `--legacy-fx-ports`, `--legacy-all`) restores the old model, cross-feed included; `--fx-delay-analog` stays accepted.
- **Why:** D2026, condition by condition:

| Condition | State |
|---|---|
| 1. Algorithm and mapping `VERIFIED` | words and poles ARM-run, shaper law within 2e-6 (promoted by pull request 2054, part of this branch), ping-pong matrix words ARM-run (D486). The engine sample scale stays `ASSUMED`; the old default carried the same (D1314a), and `--fx-delay-bus-scale` moves the renders by -61 dB or less |
| 2. Committed LLE check | `tools/lle_delay_analog.py`: the delay alone, same input. 20 one-source factory programs: 10 closer by more than 0.5 dB of residual, 0 farther; median -21.0 to -23.8 dB ([fx-delay-analog](../research/fx-delay-analog.md) s5) |
| 3. Opt-out | `--legacy-delay-analog` |
| 4. `render_hash`, sweep, guard | `render_hash` does not move (no FX segment runs long enough for a repeat), so there is nothing to re-record. Sweep of 384: below. **The 17-clip guard was not run.** |
| 5. Nothing worse without a cause | on the delay alone none is farther. In the full-sound delay share of all 47 programs `Vintage Vox J3` reads 0.13 worse (tail, under -60 dBFS): its feedback effect, the model is closer with the effect off |

- **Factory sweep** (`program_sweep`, `--engine-flags "--legacy-delay-analog"` against the default): 47 of 384 renders change, exactly the programs with an Analog delay in a sounding layer. RMS change median 0.009 dB, max 0.80 dB, 2 over 0.5 dB; no new clipping, clamped frames, NaN, Inf or silence.
- **Not covered:** the 27 Analog programs with several sounding sources are only in the full-sound comparison, where source gaps dominate. Delay feedback effects and the `Widthh` rack difference stay open (bean `ns4-7wqd`). The 17-clip guard renders `Filter Bank Ld` and `Vintage Vox J3` differently now. No hardware recording.
- **Alternatives:** keep it opt-in (rejected: the conditions hold); flip the model without the ping-pong matrix (rejected: `Resonant Peaks` and `Lush 12db Pad` stay 20 dB farther from the LLE); also flip `delay_line` or `delay_bus_scale` (rejected: separate switches with their own `ASSUMED` parts).
- **Impact:** default renders of programs with an Analog delay. Specs: [effects-and-routing](../specs/effects-and-routing.md).
