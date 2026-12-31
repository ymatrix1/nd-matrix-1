### D2150. The delay line stage and the organ ping-pong matrix stay opt-in

- **Status:** accepted
- **Decided by:** agent, applying the conditions of [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md).
- **Context:** [D1173](D1173-delay-line-level-ratio-and-storage.md) and [D486](D486-the-firmware-ping-pong-matrix-is-opt-in.md) left both switches off. [fx-delay-line](../research/fx-delay-line.md) s6 now compares the line stage with the LLE.
- **Decision:** `FirmwareFx::delay_line` and `FirmwareFx::delay_ping_pong_analog` stay off by default. The default render does not change.
- **Why:** the line stage is closer on 14 of 54 programs, but the FX bus scale at the delay input is `ASSUMED`, and D2026 asks the owner for any `ASSUMED` part (as [D2119](D2119-firmware-analog-delay-stays-opt-in.md)). On organ units the ARM capture leaves the send matrix straight and no factory program could judge a crossed one.
- **Alternatives:** flip the line stage because its measured dependence on the scale is at most 0.2 dB (rejected: a measured small effect is not that proof, D2119).
- **Impact:** process and checks only. A flip of the line stage needs the owner's approval of the scale, and the Analog model on or before it (`Flammable AT`).
