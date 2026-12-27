### D1709. The ARM to DSP clock ratio stays nominal

- **Status:** accepted
- **Decided by:** Claude (clock session, 2026-12-26); the owner can override.
- **Context:** The engine hands out `1,388,875 / 1,536,000` DSP passes per ARM tick. The ARM timer counts the ARM's 24 MHz input and the DSP frame rate comes from a separate audio clock, so on the keyboard the long-run ratio is off by the two tolerances. Neither crystal is read. The audio rate is bounded to 500 ppm by one recording ([audio-clock](../research/audio-clock.md) s9).
- **Decision:** Keep the exact integer ratio of the two design values. Do not model drift, and add no ppm setting.
- **Why:** There is no measurement to set a drift value from. A wrong value is no better than zero. The integer ratio keeps renders deterministic on every host. The effect is small: 100 ppm moves an ARM timed event by 1 ms in 10 s against the audio.
- **Alternatives:** A configurable ppm offset (rejected: a parameter without evidence, and every golden digest would depend on it). Measuring both crystals on a board (not possible: the project has no keyboard).
- **Impact:** No behaviour change. `clock.rs` states the assumption. A measured ratio would replace `PASS_NUM` / `PASS_DEN` and needs a new golden baseline.
