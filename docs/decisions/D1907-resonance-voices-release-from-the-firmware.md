### D1907. A String Res voice moves to the keys still held, over 100 ms

- **Status:** accepted 2026-12-27.
- **Decided by:** the porting session, under the owner's rule that the firmware is the reference; no default changes.
- **Context:** The opt-in resonance voices ([D1579](D1579-piano-string-res-resonance-voices.md)) ended a struck key's voice only when all its held keys were up, with a 22 ms exponential assumed from one run.
- **Decision:** Inside `--firmware-piano-resonance-voices`, a held key's release, or a damper or sostenuto lift, moves each voice of a struck key linearly over 100 ms to the gain of the keys still held, and ends it at zero. The level word is read again at that moment.
- **Why:** For a held key's release the ARM does this: 11 releases match on two pianos (`tools/arm_piano_resonance_voices.py`, [piano-resonance-voices](../research/piano-resonance-voices.md) s8). The tool checks gains and time; the linear shape is read from the disassembly at `0xC00B5C98`. The pedal and sostenuto behaviour, and that releasing the struck key moves nothing, were ASSUMED at first; the scenarios added with [D1924](D1924-resonance-voices-of-pedalled-strikes.md) check them.
- **Alternatives:** Keep the exponential (rejected: the firmware ramps linearly, and it updates the gain when only some keys are let go). A separate switch (rejected: it corrects an opt-in that is off by default).
- **Impact:** Default renders unchanged. Leaving out `--firmware-piano-resonance-voices` is the opt-out.
