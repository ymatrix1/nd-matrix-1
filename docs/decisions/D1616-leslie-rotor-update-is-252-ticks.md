### D1616. The Leslie rotor updates every 252 ARM ticks

- **Status:** proposed
- **Decided by:** pending (owner review of PR 1616)
- **Context:** the rotor's timer entry has the period 240 ticks and the port used it as the update period. The firmware's list walker looks at one entry every 4 ticks and re-arms it from the time it ran; the booted list has 21 entries ([leslie-rotor-period](../research/leslie-rotor-period.md)).
- **Decision:** `organ/rotor_arm.rs` updates the rotor every 252 ticks (10.5 ms), derived from the period word, the walk rate and the list length. `--legacy-leslie-rotor-period` (and `--legacy-all`) keeps 240.
- **Why:** the full LLE delivers the speed words at that spacing, the settled panel-model boot also holds 21 entries, and a hardware recording of the ramps agrees. The list length depends on the state (20 as the boot returns, 18 in a Vox setup), so 252 is the value of the settled organ state, not a firmware constant.
- **Alternatives:** keep 240 (nominal, 5 percent fast against the LLE); 272 from the older harness's 17 entry list (the recording rules it out).
- **Impact:** every rotor ramp is 5 percent longer, in the engine rotary and in `--leslie firmware`: slow to fast 1.04 to 1.09 s (horn) and 5.67 to 5.95 s (rotor). Steady speeds do not change. `render_hash` is byte identical before and after (it holds no speed change), so it lists no changed segment. Before and after renders of a slow to fast switch (engine rotary, 8 s, two sines): the RMS of each second agrees within 2 percent, and the samples differ from the switch on, because the longer ramp leaves the rotor phase behind for the rest of the note. The D22 clip guard with the owner's local video clips was not run (they are not available in the cloud).
