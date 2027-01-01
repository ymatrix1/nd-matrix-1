### D2097. A program load applies the organ SUSTPED bits

- **Status:** proposed 2026-12-30
- **Decided by:** the standing approval [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md), at merge after review.
- **Context:** The organ bits `160` / `408` were decoded and never applied ([organ-sustped](../research/organ-sustped.md)).
- **Decision:** A program load sets SUSTPED of organ layers A and B from them; live slots keep them and a store writes them. `--legacy-organ-sustain-pedal` opts out.
- **Why:** Mapping and hold are VERIFIED on the ARM, the hold also on the LLE.
- **Alternatives:** Opt-in (the firmware path is proven). Apply on an organ section preset load too (not traced).
- **Impact:** With the pedal, 5 of the 15 factory programs with a bit set sound longer. `render_hash` and the pedal free sweep are unchanged. The 17 clip guard was not run.
