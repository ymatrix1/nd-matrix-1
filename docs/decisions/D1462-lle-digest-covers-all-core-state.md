### D1462. The LLE digest covers all core state and memory

- **Status:** proposed 2026-12-24
- **Decided by:** pending the user (task from the parent session: faster offline oracle)
- **Context:** `LleEngine::digest` is the gate for every fast path. `core_digest` hashed registers, MODE1/2 and `DM 0x90000..0x100000`, so a wrong flag, MR, STKY bit or delay line word passed it (audit row A22, `ns4-llac`). `Core::state_mismatch` compared stack depths only.
- **Decision:** `core_digest` walks `Core::hash_state`: the architectural state, IOP, SRAM, the SDRAM (L2) window, the ISA word image and the device store. `state_mismatch` compares stack contents. Diagnostic counters, caches, peripheral model internals and stale float extension bytes stay out.
- **Why:** A gate that does not see the state cannot justify a speed change. Every tier still matched on synthetic chips and on the local v1.66 images with the wider digest.
- **Alternatives:** Keep the old digest and add a second one (two definitions, and the weak one stays the default). Hash only `DM` plus the SDRAM window (still blind to flags and MR).
- **Impact:** Digest values change: the `GOLDEN` pin of `tier_tests` is re-recorded, local `lle_golden` pins need `--write`, and digests in older notes are not comparable. Specs: [lle-engine](../specs/lle-engine.md).
