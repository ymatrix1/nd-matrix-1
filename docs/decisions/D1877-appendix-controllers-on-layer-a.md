### D1877. Appendix II controllers are received on request and act on layer A

- **Status:** accepted
- **Decided by:** agent session for `ns4-mnga`; the owner reviews it with the PR.
- **Context:** the engine ignored most numbers of manual Appendix II (p.68-70). The booted ARM writes a parameter for each of them ([midi-cc-firmware](../research/midi-cc-firmware.md)).
- **Decision:** the engine receives 25 of them only under `--firmware-appendix-cc` (opt-in; not part of `--firmware-all`). By default they are ignored, as before. The value law is `min + (v * (max - min + 1)) >> 7` (`ASSUMED` for these numbers), and the value acts on layer A of its section, as the NRPNs do.
- **Why:** the numbers and ranges are read from the firmware, but the value law, the layer A target and the Run behaviour are `ASSUMED`, and many controllers send CC71, 73 or 74 for other purposes. A default change needs validation and an approval that do not exist (review of PR 1877).
- **Alternatives:** default on with an opt-out (changes the sound of existing MIDI parts on unvalidated assumptions); every layer of the section, as CC59 / CC60 do (moves layers the player did not address); wait for a layer focus state (keeps them ignored).
- **Impact:** default behaviour does not change. With the switch, a MIDI part that sends these numbers changes the sound. CC59 / CC60 and the NRPNs keep their targets.
