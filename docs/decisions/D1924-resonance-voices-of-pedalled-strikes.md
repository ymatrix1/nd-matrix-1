### D1924. String Res voices of strikes under the damper pedal build at the lift

- **Status:** accepted 2026-12-27.
- **Decided by:** the porting session, under the owner's rule that the firmware is the reference; no default changes.
- **Context:** The opt-in resonance voices ([D1579](D1579-piano-string-res-resonance-voices.md)) were not built for a strike under the damper pedal. The ARM queues the job and runs it at the lift.
- **Decision:** Inside `--firmware-piano-resonance-voices`, replay the queue at the lift: per struck key the struck key's voices, for the keys held at the strike, with the lift rise times and the level decayed by the wait; releases made under the pedal then apply. A half pedal does not make a strike wait (EMPIRICAL, one uncommitted run).
- **Why:** 8 pedal lift and 4 pedal release scenarios match the ARM (`tools/arm_piano_resonance_voices.py`, [piano-resonance-voices](../research/piano-resonance-voices.md) s9).
- **Alternatives:** Build at the strike and hold the voices silent (rejected: the firmware takes no voice until the lift). Build for the keys held at the lift (rejected: the ARM counts the keys held at the strike).
- **Impact:** Default renders unchanged. Leaving out `--firmware-piano-resonance-voices` is the opt-out.
