### D1416. Aux KB notes give the piano the internal velocity

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** under D1307 an Aux note reaches the piano as the velocity nearest to its `r8`, which is inexact for Medium and Hard.
- **Decision:** with the same switch, a piano sound with a level model takes its velocity position of an Aux note as the firmware touch table at `r8` ([system-velocity-curves](../research/system-velocity-curves.md)). The tables come from the user's OS update file. With the soft pedal down the note plays the curve of its shifted velocity instead (ASSUMED).
- **Why:** it is the lookup the voice init makes, and the tables must not be committed (D128).
- **Alternatives:** keep the nearest velocity; a second switch (the old behaviour is only an approximation of the same law); carry `r8` as the velocity through every engine path (much larger change).
- **Impact:** default renders are unchanged. With the switch on, Aux Medium and Hard piano notes can take another stroke and level at low velocities. The synth is unchanged.
