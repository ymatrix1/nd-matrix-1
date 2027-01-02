### D2150. The delay line stage is the default on the firmware's delay

- **Status:** proposed (accepted when the pull request passes review and is merged)
- **Decided by:** the repo owner approved the assumed FX bus scale, 2027-01-01, answering the agent's question "Do you approve the assumed FX bus scale, so the delay line can go default?" with "yes approve".
- **Context:** [D1173](D1173-delay-line-level-ratio-and-storage.md) left the stage off because the engine sample taken as the FX bus sample is `ASSUMED`. On the engine's Analog model (`tanh`) the stage made two programs differ more from the LLE.
- **Decision:** `FirmwareFx::delay_line` is on. `--legacy-delay-line`, `--legacy-fx-ports` and `--legacy-all` turn it off. It runs on a Digital delay, and on an Analog one only with `delay_analog_fw`. `delay_analog_fw` stays opt-in ([D2119](D2119-firmware-analog-delay-stays-opt-in.md)): the owner has not approved it. `delay_bus_scale` and `delay_ping_pong_analog` stay off.
- **Why:** on 54 factory programs with the delay alone, 13 are closer to the LLE and none farther; the median residual goes from -21.7 to -22.2 dB ([fx-delay-line](../research/fx-delay-line.md) s6).
- **Alternatives:** the stage on every delay (rejected: `Flammable AT` 0.7 dB farther); with the Analog model too (23 closer, none farther; waits for the owner).
- **Impact:** renders with a Digital delay change; Analog delays and `render_hash` do not. The 17 clip guard was not run. Specs: [effects-and-routing](../specs/effects-and-routing.md). Supersedes the "stays opt-in" part of D1173.
