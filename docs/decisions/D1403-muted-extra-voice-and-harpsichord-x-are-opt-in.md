### D1403. The muted extra voice and the harpsichord velocity shift are opt-in

- **Status:** proposed 2026-12-23 (decided when the PR is merged)
- **Decided by:** task from the coordinating session of the repository owner's "implement what can be done" request; the merge decides. A default flip is the owner's separate call (D22).
- **Context:** the native-against-LLE piano level before the fader differs from one sound to another ([piano-layer-b-bus](../research/piano-layer-b-bus.md)). All 38 factory pianos were compared on one program ([piano-sound-level](../research/piano-sound-level.md)). Two causes: the default engine plays the extra voice that the SMP mutes (classes 1, 2, 3, 5, 6), and the firmware shifts the harpsichord velocity word `X >> 2`.
- **Decision:** add `--firmware-piano-extra-mute` and `--firmware-piano-harpsichord-touch`, both off by default and in no bundle.
- **Why:** both are read from the firmware and agree with the LLE. With them and `--piano-slew-fw`, all 38 sounds differ from the LLE by the same -1.99 dB. A default change needs the owner's approval: the first switch lowers 250 of the 272 factory programs that play a piano by about 6 dB in the attack.
- **Alternatives:** flip the defaults now (rejected: D22). A per-class gain trim (rejected: it would fit the symptom; the extra voice has its own stroke and envelope). Require `--piano-slew-fw` for the mute (rejected: it also changes the envelope).
- **Impact:** default render unchanged. New switches on both piano layers, `tools/piano_sound_bus.py`, spec and roadmap. The class 7 link to the firmware's flag byte is ASSUMED.
