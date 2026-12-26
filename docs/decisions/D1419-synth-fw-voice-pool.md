### D1419. The ARM's shared voice pool is an opt-in switch

- **Status:** superseded by [D1599](D1599-synth-voice-pool-on-by-default.md)
- **Decided by:** agent (opt-in only, D22)
- **Context:** the engine gives each synth layer 16 voices and cuts the quietest one. The ARM shares 48 voices between layers A, B and C and cuts the released voice with the oldest note-on, else the oldest held one ([synth-voice-pool](../research/synth-voice-pool.md), audit G21).
- **Decision:** port it behind `--synth-fw-voice-pool`, default off. A finished voice counts as free and a cut voice stops without a fade (both ASSUMED).
- **Why:** pool size and steal order are read straight from the ARM's key status words; the fade and any voice-finished report are not known.
- **Alternatives:** change only the steal order within 16 voices per layer (still cuts a single layer at a third of the hardware's count); make it the default now (needs the owner).
- **Impact:** default renders unchanged. With the switch on, one layer can use 48 voices, the total is at most 48 (an arpeggio step on a full pool sounds its new voices, up to 16 per layer in Poly, on top of that for one frame before the cut), and which note is cut changes when the pool is full. While an arpeggio could pass the pool the engine renders frame by frame, which costs CPU.
