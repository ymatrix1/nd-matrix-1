### D1392. Modelled piano pedal noise is an opt-in synthesis of our own

- **Status:** superseded 2026-12-24 by [D1424](D1424-modelled-pedal-noise-is-the-default.md).
- **Decided by:** owner (the flip that supersedes it).
- **Context:** The hardware plays pedal noise from a `.npdl` recording that is not available (OQ91). The core imitated it with filtered white noise whose constants had no reference. The owner asked for a better synthesis from open source or a published method (2026-12-23, reported by the coordinating session).
- **Decision:** `piano/pedal_noise/` models the noise (modal body, felt, stop click, rumble, string send) behind `--modeled-pedal-noise` / `PianoLayer::modeled_pedal_noise`, default off. No third-party code or samples.
- **Why:** Nothing here can be checked against the instrument, so the default must not change without listening. Method and sources: [piano-pedal-noise-synthesis](../research/piano-pedal-noise-synthesis.md).
- **Alternatives:** Keep the old thump only (rejected: the owner asked for better). Use CC-licensed pedal recordings (not done: needs the owner's approval to download, and audio is not committed). Copy code from the MIT projects (not needed: the method is small and their values are cited).
- **Impact:** Default render unchanged. With the switch, the three pedals use the new model; `Piano Pedal Noise Level` and the Pedal Noise switch still apply. All constants are ASSUMED. PANIC and switching Pedal Noise off stop the sound.
