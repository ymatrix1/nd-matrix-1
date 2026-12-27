### D1711. FX chain defaults agree with the booted firmware: no change

- **Status:** accepted.
- **Decided by:** research task (ns4-3o4j). Owner rule: "you can go on flipping what is validated against firmware" (translated from Portuguese).
- **Context:** the 8 chain words are already the engine defaults (D308, D410). The bean asked for an LLE comparison and for the cause of the Vox A:84 score.
- **Decision:** Keep the 8 defaults. Count the ARM side as VERIFIED for all 8 and the DSP side for 4 (`mod1_amount`, `eq_mid_freq_hz`, `delay_mix`, `delay_feedback`). Drop the Vox A:84 item: it was a preset reset the engine no longer does.
- **Why:** all 96 unit cells hold the table value and every word pushed at boot agrees. The other 4 ids push nothing at boot ([fx-defaults-lle](../research/fx-defaults-lle.md)).
- **Alternatives:** keep the bean open for a hardware clip (rejected: the task has no keyboard, OQ34 keeps the clip).
- **Impact:** no code path or render changes.
