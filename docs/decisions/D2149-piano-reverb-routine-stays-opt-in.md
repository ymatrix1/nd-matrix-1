### D2149. The piano reverb routine stays opt-in until the owner approves it

- **Status:** accepted
- **Decided by:** agent, applying the conditions of [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md) after the review of pull request 2149.
- **Context:** [D1725](D1725-synth-reverb-call-rate.md) kept `--fx-reverb-piano-routine` opt-in because no piano render could judge it. With the same effects-off audio on both sides the LLE can ([fx-reverb-piano-lle](../research/fx-reverb-piano-lle.md)).
- **Decision:** `FirmwareFx::reverb_piano_routine` stays off. The default render does not change.
- **Why:** 61 of 64 programs are closer to the LLE and none farther in residual, but four Room programs have a level or width gap over 1 dB larger and `Velvet Bop` is 2.8 dB farther in its first window. No fix exists, and D2026 condition 5 asks for one.
- **Alternatives:** flip on the residual alone (rejected: looser than D2026, needs the owner).
- **Impact:** checks only: `tools/lle_reverb_piano.py`, and the Spring 2-frame routine is now held to the oracle (`tests_fw_rvb_piano.rs`). With the switch on, a piano layer's reverb block delays the layer (dry included) by 2 frames instead of 4. The owner can approve the flip.
