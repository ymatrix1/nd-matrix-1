### D2004. Poly key pressure is channel aftertouch

- **Status:** proposed
- **Decided by:** agent session for `ns4-mcfu`; the owner reviews it with the pull request.
- **Context:** the engine dropped `0xA0`. The booted ARM queues it with channel pressure and its consumer reads the channel and the value only ([midi-cc-open-controllers](../research/midi-cc-open-controllers.md)).
- **Decision:** the engine acts on poly pressure of any key as channel aftertouch of the same value, only under `--firmware-appendix-cc` (opt-in); by default it is ignored, as before. It stays opt-in until the owner says otherwise. The plugin's firmware bridge, itself off unless chosen, forwards it to the firmware. MIDI learn does not take it as a source. The same pull request receives CC 93, 94, 95, 107 and 110 under that switch ([D1877](D1877-appendix-controllers-on-layer-a.md)).
- **Why:** the behaviour is read from the running firmware, but the owner has not approved a default change.
- **Alternatives:** on by default as [D1836](D1836-midi-controllers-the-manual-omits.md) (waits for the owner); a switch of its own (more options for one message); the highest pressure of all keys (the firmware keeps no per key state).
- **Impact:** default behaviour does not change in the engine. With the switch, a MIDI part with poly pressure moves aftertouch morphs.
