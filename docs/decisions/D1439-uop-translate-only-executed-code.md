### D1439. The LLE uop tier translates only the code it has run

- **Status:** accepted.
- **Decided by:** the task of the LLE speed work (bean `ns4-orsp`), Claude Code session.
- **Context:** `TierNode` armed the uop engine with the extent of the non-zero parcels, so the data tables of a booted image were translated and every store into them was `smc` (1.4 to 4.5 million per node in 2400 ticks of OS v1.66).
- **Decision:** arm with no range; record each pc that runs without a block and translate it at the pass boundary (`Core::uop_discover`, `uop_pass::arm_discovering`).
- **Why:** data is never translated, no address comes from a firmware image, and code reached later (a note, a program) is picked up. EMPIRICAL: 189.3 s to 2.83 s, same digest as the interpreter ([lle-engine](../specs/lle-engine.md)).
- **Alternatives:** cut the extent scan at a fixed pc (an address from one image); probe a few passes at boot (`probe_ranges`; misses code that only later events reach); finer dirty bits (data would still be translated).
- **Impact:** a pass that reaches new code allocates. `uop-report`, `lle_sharc_bench` and `lle_gates` keep the extent scan.
