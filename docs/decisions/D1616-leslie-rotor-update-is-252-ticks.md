### D1616. The Leslie rotor updates every 252 ARM ticks

- **Status:** proposed
- **Decided by:** pending (owner review of PR 1616)
- **Context:** the rotor's timer entry has the period 240 ticks and the port used it as the update period. The firmware's list walker looks at one entry every 4 ticks and re-arms it from the time it ran; the booted list has 21 entries ([leslie-rotor-period](../research/leslie-rotor-period.md)).
- **Decision:** `organ/rotor_arm.rs` updates the rotor every 252 ticks (10.5 ms), derived from the period word, the walk rate and the list length.
- **Why:** the full LLE delivers the speed words at that spacing, and a hardware recording of the ramps agrees.
- **Alternatives:** keep 240 (nominal, 5 percent fast against the LLE); 272 from the older harness's 17 entry list (the recording rules it out).
- **Impact:** every rotor ramp is 5 percent longer, in the engine rotary and in `--leslie firmware`. Steady speeds and `render_hash` do not change.
