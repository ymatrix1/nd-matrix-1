### D1398. A full pedal lift does not return a priority Off mono voice, under the firmware hold switch

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** the ARM releases a Mono or Legato voice with priority Off when a full pedal lifts, without returning to a key still down; half pedal, sostenuto, Low and High return ([synth-voice-mode](../research/synth-voice-mode.md) section 5). The engine returned in every case.
- **Decision:** apply it under `--firmware-sustain-hold`, also to the release of a latched sostenuto, which the ARM treats as that lift. No new switch.
- **Why:** it is one more rule of the firmware pedal hold that switch already ports, verified by the same kind of ARM run.
- **Alternatives:** put it under `--synth-mono-return-law` (that switch is about which key is returned to, not about pedals); a separate switch (two switches for one pedal law).
- **Impact:** default renders unchanged. With the switch on, a priority Off mono line goes quiet at a full pedal lift instead of restarting the held key. A default flip needs the owner's approval.
