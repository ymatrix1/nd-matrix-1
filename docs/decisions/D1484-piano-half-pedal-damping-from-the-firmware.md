### D1484. The firmware half pedal damping is opt-in

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** a release under a half pedal played a fixed 180 ms ([piano-half-pedal](../research/piano-half-pedal.md)).
- **Decision:** add `--firmware-piano-half-pedal`, in no bundle. A voice released under a half pedal takes the time of its sound's per-key release code plus the class offset, computed by the release law; the extra voice, muted on the hardware, falls with the main one. `--piano-slew-fw` voices are not affected. A note struck under the half pedal takes the second normal stroke as its extra voice, so its key-up record follows the ARM.
- **Why:** the offsets and the table entries equal the ARM words, and computing the time needs no firmware data (D128).
- **Alternatives:** read the table from the OS update file (at most 2.2 % closer); make it the default (needs the owner's approval, no hardware check).
- **Impact:** default renders are unchanged. With the switch on, half pedal releases ring longer and the Clavinet holds.
