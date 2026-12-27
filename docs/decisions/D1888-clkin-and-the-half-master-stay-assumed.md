### D1888. `CLKIN` 22.222 MHz and `MASTER_HALF_HZ` stay ASSUMED

- **Status:** accepted
- **Decided by:** Claude (clock session, 2026-12-27); the owner can override.
- **Context:** `ns4-aclk` left one item: read the SPI1 users (OQ45 b), then retire the `ASSUMED` tag of `MASTER_HALF_HZ` / `CLKIN` if the firmware allows it. The read is done ([audio-clock](../research/audio-clock.md) s11): the SPI1 users are the DSP links and a channel scanner; no converter is set up over I2C, SPI or the ARM audio port in the paths read; no DSP image addresses a serial block that could do it (the 2157x ones use only SPI2, as a slave).
- **Decision:** Keep `MASTER_HALF_HZ = 512 F` and `CLKIN = 22.222 MHz` as `ASSUMED`, with the same values. State in the doc comment that the factor 512 has no evidence of its own.
- **Why:** No firmware byte states a converter `MCLK / fs`, so there is nothing to tie the oscillator to `F`. What still supports the value is the PLL limit (`PLLM = 18` allows at most 22.2222 MHz on the 400 MHz grade), and the chip grade is not read. The arpeggiator step and the demo pitch measure `F`, which comes from the SPORT pins, not from `CLKIN`.
- **Alternatives:** Tagging it `EMPIRICAL` on the recordings (rejected: they do not depend on `CLKIN`). Changing the value or the factor (rejected: no evidence for another one, and every cycle budget would move).
- **Impact:** No behaviour or constant changes. Doc comments in `crates/nord-sharc/src/audio_clock.rs` and `crates/nord-lle/src/clock.rs`; new `tools/arm_spi_users.py` and `audio_clock.py bus`. Retiring the tag needs a board reading or a measurement (OQ45 a, c; `ns4-cdes`).
