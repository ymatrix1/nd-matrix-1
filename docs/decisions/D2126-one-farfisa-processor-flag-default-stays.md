### D2126. One flag turns the Farfisa firmware path on; the default stays native

- **Status:** proposed 2026-12-30
- **Decided by:** the owner at merge.
- **Context:** `--farfisa-processor on` did nothing without `--tone-source farfisa`, and the native model reads 5 to 7 dB above the LLE ([farfisa-level](../research/farfisa-level.md)).
- **Decision:** A built processor stage selects the divider on `ModelDefault` or `Firmware`, and the flag turns the generator's LFO on unless `--farfisa-vibrato off`. The default is not flipped.
- **Why:** The one flag path reads within 0.1 dB of the LLE. A default flip is outside [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md) while parts of the path are `ASSUMED`, and the block time misses the PRD mean budget (TD-15).
- **Alternatives:** Flip the default now (needs the owner); scale the native model (fitted, no firmware basis).
- **Impact:** Only runs with `--farfisa-processor on` change. No default render changes.
