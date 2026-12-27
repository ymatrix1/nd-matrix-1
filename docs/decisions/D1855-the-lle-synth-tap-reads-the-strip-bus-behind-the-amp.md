### D1855. The LLE synth tap reads the strip bus behind the amp stage

- **Status:** accepted
- **Decided by:** Claude (session on bean ns4-t4pr)
- **Context:** The opt-in tap added the voice records, which the Filter Drive stage reads before it applies the amp gain. So a note never released, and release checks needed the firmware routing.
- **Decision:** The tap adds the strip buses `DM(0xB135C + 8 s)`, s = 0..5, which that stage writes. The record dump (`NS4_VOICE_DUMP`) stays on the records. The fingerprint tag changes, so pins of the old tap do not compare.
- **Why:** The bus carries envelope, velocity and drive, releases with the key, and tracks the firmware routing's envelope ([synth-voice-output-stage](../research/synth-voice-output-stage.md) s3).
- **Alternatives:** (a) Multiply the records by the gain word in the tap: repeats firmware arithmetic the run already does. (b) Retire the tap for the firmware routing: the routing does not run in the golden replay matrix (D1529).
- **Impact:** Levels measured with the old tap are not comparable with new ones. Off by default, so no default output or pin changes.
