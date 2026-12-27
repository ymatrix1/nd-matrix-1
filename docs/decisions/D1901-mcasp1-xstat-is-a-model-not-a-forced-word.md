### D1901. McASP1 `XSTAT` reads 0 from a model, not from the poll breaker

- **Status:** proposed
- **Decided by:** agent (`ns4-lla3` task)
- **Context:** [D270](D270-the-arm-poll-breaker-forces-values-only-for-a-boot-only.md) lists `XSTAT` as a boot-only forced word. The firmware writes `0xFFFF` to clear the flags and then spins while `XDATA` is set.
- **Decision:** `regs.rs` answers `XSTAT` with 0 and the allow-list drops the word.
- **Why:** TRM SPRUH94D table 25-41: the flags are cleared by writing 1, and `XDATA` clears once `XBUF` is written, which the DMA does. Message digests and boot length are unchanged on v1.66 and v1.68 ([arm-poll-census](../research/arm-poll-census.md) s8).
- **Alternatives:** Keep the forced word (no register behaviour behind it). A McASP and DMA model (nothing else reads it).
- **Impact:** The allow-list is four words. The value stays `ASSUMED` (OQ51).
