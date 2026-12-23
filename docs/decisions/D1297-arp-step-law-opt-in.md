### D1297. The firmware arpeggiator step selector is opt-in

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** the engine's Random, ZigZag, Poly and KB Sync behaviour came from the manual. The ARM selector is recovered and checked ([arp-step-law](../research/arp-step-law.md)).
- **Decision:** add `--synth-arp-step-law` for Arp and Poly; keep the default. It takes the ARM RANGE pool size by itself, so the RANGE panel steps, STORE and morph use the ARM detents under it. Gate mode is unchanged.
- **Why:** the selector is verified on the ARM, but no hardware recording compares Poly, ZigZag or the wide-chord order, and the manual disagrees on ZigZag in Poly.
- **Alternatives:** enable by default (no D22 comparison); extend `arp_firmware_walk` in place (would change default renders); require `--synth-arp-range-law` too (the pool size is part of the selector).
- **Impact:** default renders unchanged. STORE now keeps a direction dialed in Poly or with RUN off, with or without the switch. A default flip needs the comparison and the owner's approval.
