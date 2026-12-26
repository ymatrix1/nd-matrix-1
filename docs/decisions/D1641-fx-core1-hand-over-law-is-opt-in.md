### D1641. The real FX Core1 hand-over law is opt-in in the LLE

- **Status:** proposed
- **Decided by:** (owner to decide the default)
- **Context:** FX Core2 waits for Core1's pass counter. The `FxPeer` stand-in counts 0, 1 to 7; the real Core1 of v1.66 counts 8 down to 1, so Core2 rebases its pointer triples every eighth pass instead of once ([lle-image-checks](../research/lle-image-checks.md) s2).
- **Decision:** `NS4_LLE_FX_PEER=core1` presents `8 - pass % 8` and leaves Core2's own counter alone. The default stays the stand-in.
- **Why:** The law changes the LLE output and its digest pins; a default that changes sound is the owner's call.
- **Alternatives:** Flip the default now (rejected: not the owner's decision yet). Read Core1's word across nodes in the engine (not needed: the law matches Core1 over 64 passes).
- **Impact:** `fx_run.rs` (`PeerLaw`), `lle_image_checks.rs`, `lle-engine.md`. No change without the variable.
