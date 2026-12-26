### D1499. The Clav variation is not ported: it has no firmware effect

- **Status:** accepted
- **Decided by:** the session, on the orchestrator's instruction (port only if the firmware uses the value)
- **Context:** `piano.clav_variation` (`Edt_Pno_kVariation`) is decoded and unread; 6 factory programs count in the feature gap census with effect UNCONFIRMED.
- **Decision:** Keep it decoded and unread. Add no switch. Remove the census rule.
- **Why:** On OS v1.66 the recall, sound setup and note messages the ARM sends to the DSP and SMP are identical for every value, while the parameter store follows the value ([piano-clav-variation](../research/piano-clav-variation.md)).
- **Alternatives:** An opt-in with invented pickup or size variants: rejected, there is no firmware basis. Keep the census row: rejected, it would report a gap that does not exist.
- **Impact:** No engine change. Census: piano `unmodelled` 6 to 0, programs with any `unmodelled` feature 307 to 304. Revisit if another Clav sound file or OS version appears.
