### D2119. The firmware Analog delay stays opt-in; its ping-pong takes the firmware matrix

- **Status:** superseded by [D2150](D2150-delay-line-and-analog-mode-defaults.md) (the default); the ping-pong part stands
- **Decided by:** agent, applying the conditions of [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md) after the review of pull request 2119.
- **Context:** [D1177](D1177-delay-analog-mode-from-firmware-words.md) kept `--fx-delay-analog` opt-in. [D1314a](D1314a-every-verified-switch-is-the-default.md) kept the ping-pong matrix off the Analog delay, because the engine's `tanh` drive had no known place in the crossed loop.
- **Decision:** `FirmwareFx::delay_analog_fw` stays off by default. With it, an Analog ping-pong delay takes the firmware send matrix (organ units do not). The default render does not change.
- **Why:** D2026 asks the owner for any `ASSUMED` part. The shaper is driven by the engine's sample as if it were the FX bus sample, and that scale is `ASSUMED`. It is not proven: the bus scale of `--fx-delay-bus-scale` is measured on the LLE, but it holds only where the native voice level matches the firmware's, which is not shown per program. A measured small effect (the bus scale moves 20 one-source renders by -61 dB or less) is not that proof. The matrix needs no drive placement here, because the firmware model has no drive in the loop.
- **Alternatives:** flip the default (rejected: the `ASSUMED` scale); keep the engine cross-feed with the firmware model (rejected: `Resonant Peaks` and `Lush 12db Pad` stay about 20 dB farther from the LLE).
- **Impact:** only renders with `--fx-delay-analog`. Specs: [effects-and-routing](../specs/effects-and-routing.md).

**Measured** (`tools/lle_delay_analog.py`, [fx-delay-analog](../research/fx-delay-analog.md) s5): on the delay alone, 10 of 20 one-source factory programs are closer than with the engine model and none farther. Over 384 programs, with the switch on, 47 renders differ from the default (RMS change at most 0.80 dB, no new clipping, NaN or silence).

**Missing for a default flip:** either the owner's approval of the `ASSUMED` scale, or a proof of it (the native level at the delay input against the firmware bus, per unit, or a hardware recording). The 17-clip guard has not been run.
