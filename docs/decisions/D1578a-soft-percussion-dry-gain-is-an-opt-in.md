### D1578a. The Soft percussion dry gain of the ARM is an opt-in

- **Status:** superseded 2026-12-26 by D1598a
- **Decided by:** Claude, under the owner's rule that defaults change only with their OK.
- **Context:** D1314a applies the 0.7 dry gain for Normal and Soft. The ARM writes 1.0 again for Soft ([organ-percussion-soft-dry](../research/organ-percussion-soft-dry.md)).
- **Decision:** `--b3-percussion-soft-dry on` leaves the drawbars at full level with Soft percussion. Default off.
- **Why:** it changes the sound of every Soft percussion program by 3.1 dB on the drawbars.
- **Alternatives:** change the default now (needs the owner).
- **Impact:** default renders unchanged. With the switch `B3 Old Forest` moves from -2.8 to -0.1 dB against the LLE.
- **Correction 2026-12-26:** the LLE level in Impact was given without the 6.02 dB to DAC terms (read -8.8 to -6.1 dB). Superseded as a default by D1598a.
