### D1579. The firmware's String Res resonance voices are opt-in

- **Status:** proposed 2026-12-25.
- **Decided by:** nobody yet. No A/B was made.
- **Context:** With String Res on, the ARM adds sample voices at a strike over held keys ([piano-resonance-voices](../research/piano-resonance-voices.md)). The engine runs 12 invented modal resonators instead. The owner asked to port what is left (relayed by the coordinating session, 2026-12-25).
- **Decision:** Add `--firmware-piano-resonance-voices` (`PianoLayer::set_firmware_resonance_voices`): the voices as the ARM builds them, with the modal resonators silent. Its interval and partial tables are read at runtime from the user's OS update file. Off by default and not part of `--firmware-all`.
- **Why:** The keys, positions and gains match the ARM, but nothing was compared with audio, and the release of the voices is mostly assumed.
- **Alternatives:** Change the default (rejected: not validated). Store the tables (rejected: D128). Wait for the reuse of quiet voices (rejected: it needs voice bookkeeping the engine does not have, and it changes no new voice).
- **Impact:** Default renders unchanged. With the switch and an OS file, grands and uprights with String Res add up to one voice per held key and one per reinforced partial, in free slots only.
