### D1266. The compressor's second detector threshold is opt-in

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** the port writes `c[-0x18]` with the `kCmpAmt` threshold. The firmware never writes it: the FX image holds `0.0`, so the second detector on the same linked peak is a 0 dBFS limiter ([fx-compressor-limiter](../research/fx-compressor-limiter.md)). The D187 oracle null could not see it, because the oracle tool copied the port's word.
- **Decision:** add `--fx-compressor-limiter` (`FirmwareFx::compressor_limiter`), which keeps the image word; keep the default. `--fx-defaults-firmware` also sets the boot Mod 1 / Mod 2 rates in Hz on a chain with no program.
- **Why:** the image word and the ARM writes are read, and the port with `0.0` nulls the SHARC oracle at -98 to -108 dB. The switch makes compressed programs louder (6.7 dB at a 0 dBFS peak, `kCmpAmt` 95), and D22 wants numbers and the owner's approval first.
- **Alternatives:** change the default now (no 384-program before / after); add the rates to the generated defaults table (the `--fx-defaults-reset*` ablations would then overwrite loaded program rates).
- **Impact:** default renders unchanged. A default flip needs the 384-program before / after and the owner's approval.
