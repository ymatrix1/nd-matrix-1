### D2149. The piano layers' reverb runs the firmware's 2-frame routine by default

- **Status:** proposed (accepted when the pull request passes review and is merged)
- **Decided by:** agent, applying [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md).
- **Context:** [D1725](D1725-synth-reverb-call-rate.md) kept `--fx-reverb-piano-routine` opt-in because no piano render could confirm it. With the same effects-off audio on both sides and the firmware routing, the LLE can.
- **Decision:** `FirmwareFx::reverb_piano_routine` is on. `--legacy-reverb-piano-routine`, `--legacy-fx-ports` and `--legacy-all` turn it off.
- **Why:** the routine matches the oracle word for word, the firmware calls it once per DSP pass, and on 64 factory programs 61 are closer to the LLE and none farther ([fx-reverb-piano-lle](../research/fx-reverb-piano-lle.md)). Four Room programs have one secondary gap larger, listed there; the reading of its cause is `ASSUMED`.
- **Alternatives:** keep it opt-in until the late Room tail correlates (rejected: the old routine is farther there too, in every program's residual).
- **Impact:** every piano layer with a reverb has a shorter tail; `render_hash` moves in the `engine` segment; 137 of 384 factory renders change, one by 1 dB RMS or more. The 17 clip guard was not run. Specs: [effects-and-routing](../specs/effects-and-routing.md).
