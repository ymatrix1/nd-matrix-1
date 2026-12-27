### D1900. The SPORT DMA wire is opt-in; the pass copy stays the default

- **Status:** proposed
- **Decided by:** the session of bean `ns4-sp0r`, 2026-12-27. The owner has not reviewed it.
- **Context:** the tone to FX strips can now move over the D364 SPORT DMA model, programmed from the booted chips' registers ([dsp-pass-phase](../research/dsp-pass-phase.md) s6). On five runs of four factory programs its output is the pass copy's, 4 frames later.
- **Decision:** `NS4_LLE_SPORT_WIRE=1` turns it on. Unset, the firmware routing copies the strips as in D482.
- **Why:** the content is the same, so the copy loses nothing but a constant delay; a default change moves every oracle digest and local golden pin. The wire's extra delay rests on one assumed frame clock (OQ105).
- **Alternatives:** make it the default (rejected, above); clock the chips' own peripheral models by enabling `Sc57x` on the LLE cores (rejected: it reroutes register and L2 accesses of every core, a larger change than the wire needs).
- **Impact:** `crates/nord-lle/src/fw_route/wire.rs`, `BusNode::set_dma_select`. No default render changes. The wire runs the passes of a tick single threaded and needs PNO, ORG and FX core 1.
