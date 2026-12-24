### D1541. A full synth layer cuts released voices first, then the oldest note-on

- **Status:** proposed
- **Context:** With its 16 voices in use, a layer cut the voice with the lowest amp envelope. A note still in its attack is the lowest, so the next note-on cut it.
- **Decision:** A full layer cuts in the order of the ARM's voice pool: released before held, then the older note-on. No switch keeps the old order.
- **Why:** The order is VERIFIED on the ARM for its shared pool ([synth-voice-pool](../research/synth-voice-pool.md)), and it never cuts the newest note. Applying it to the 16 voice limit of a layer, which the ARM does not have, is ASSUMED. `render_hash` does not change.
- **Alternatives:** Keep the quietest voice and skip voices in attack (a rule with no evidence); make the pool the default (48 voices, a larger change that is the owner's call).
- **Impact:** The sound changes only when a layer runs out of voices. The owner runs the D22 guard before merge.
