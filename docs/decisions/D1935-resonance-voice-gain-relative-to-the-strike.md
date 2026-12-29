### D1935. String Res gain words are relative to the 0.25 of a struck note's voice

- **Status:** accepted 2026-12-27.
- **Decided by:** the porting session, under the owner's rule that the firmware and the LLE are the references; no default changes.
- **Context:** The opt-in resonance voices ([D1579](D1579-piano-string-res-resonance-voices.md)) used the ARM gain words as absolute engine gains. The ARM writes 0.25 to a normal strike's own voice, which the engine plays as 1.0.
- **Decision:** Inside `--firmware-piano-resonance-voices`, play every resonance gain word divided by 0.25.
- **Why:** The 0.25 is read on the ARM (`tools/arm_piano_resonance_voices.py`), and with one held key the native signal then matches the LLE within 1.6 dB on 4 pianos and 3 intervals, against about 12 dB under before ([piano-resonance-voices](../research/piano-resonance-voices.md) s10).
- **Alternatives:** A fitted level constant (rejected: the factor is a firmware word). Turn the voices on by default (rejected: the walk and reuse rule is not ported).
- **Impact:** Default renders unchanged. With the switch, the resonance voices are 12.04 dB louder. Leaving out the switch is the opt-out.
