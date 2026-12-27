### D1518. A pedal noise voicing fitted to Salamander recordings is opt-in

- **Status:** accepted 2026-12-24.
- **Decided by:** owner, 2026-12-24, after listening to the A/B renders: "Keep the current noise" (translated from Portuguese). Reported by the coordinating session. The default stays and the Salamander voice stays opt-in.
- **Context:** The modelled pedal noise (D1424) was chosen by ear. The owner asked to search the Nord demos for an isolated pedal noise and to compare with Salamander Grand Piano V3, approving its download (2026-12-24, reported by the coordinating session). The demos held no usable event. The library differs from the model in level, length and pedal-up colour.
- **Decision:** Add `--salamander-pedal-noise` (`PianoLayer::set_salamander_pedal_noise`), the same model with constants fitted to the four pedal files. It is off by default and not part of `--firmware-all`. No audio is committed.
- **Why:** One library's mix is not the instrument, so it does not justify changing a sound the owner picked. A switch lets the owner compare the two. Numbers: [piano-pedal-noise-compare](../research/piano-pedal-noise-compare.md).
- **Alternatives:** Change the default (rejected: not asked for). Report only, with no switch (rejected: the difference has to be heard). Play the CC BY recordings (not done: audio is not committed).
- **Impact:** Default renders unchanged. With the switch, pedal noise is about 19 to 22 dB quieter for a fast pedal, rumbles while the pedal is held, and soft and sostenuto are 20 dB quieter (ASSUMED). Constants are EMPIRICAL (Salamander Grand Piano V3, Alexander Holm, CC BY 3.0).
