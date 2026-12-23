### D1373. The piano String Res gate is opt-in, and the key-up starts where the ARM starts it

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** three open items of [piano-dyncomp-soft-release](../research/piano-dyncomp-soft-release.md): the ARM gates its String Res job on a byte of the sound file, the engine picked another key-up record than the ARM on some sounds, and the shaped and ramp releases were unported.
- **Decision:** (1) add `--firmware-piano-string-res-gate`, in no bundle, which silences the engine's resonators on a sound with byte `0x54B` = 0. (2) Correct the key-up start position of D1107 inside the opt-ins that play that record; no new switch. (3) Port nothing for the shaped and ramp releases.
- **Why:** (1) the gate is read from the listing, but the resonators it silences are not the firmware's job. (2) D1107's law was wrong for every sound without a damper-down stroke and for String Res off; the new one equals the ARM in 180 of 180 fresh-boot runs, and those switches exist to follow the ARM. (3) The ARM computes the shaped words by a law that is not traced, and what ends a ramp is unknown.
- **Alternatives:** fold (1) into `--piano-type-gating` (that switch follows the manual by type); keep the old position behind a second switch; fit a shape to the one captured pair of words.
- **Impact:** default renders are unchanged. Renders under `--piano-keyup-fw`, `--piano-slew-fw` or `--firmware-piano-soft-release` can play another key-up stroke (134 factory piano layers have a sound where some note does). With the gate on, 52 factory layers lose the resonators.
