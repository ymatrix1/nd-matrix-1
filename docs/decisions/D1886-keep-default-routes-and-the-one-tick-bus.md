### D1886. `default_routes` and the one tick bus stay; the firmware routing is what follows the images

- **Status:** proposed
- **Decided by:** the session of bean `ns4-lla4`, 2026-12-27. The owner has not reviewed it.
- **Context:** the images show that `load::default_routes` is wrong in shape (no `fx1 -> fx2` ring, three split blocks, DAC on FX core 1) and that a chip to chip hop costs two periods, where `AudioBus` keeps one tick ([dsp-pass-phase](../research/dsp-pass-phase.md)).
- **Decision:** `default_routes` and the bus latency do not change. `fw_route` (D482, the default of `lle_engine_run` by D1751) remains the path that follows the descriptors; the two period latency is modelled only by a wire that moves the rings.
- **Why:** the bus carries stereo frames and cannot express 80 word blocks split over two cores; tests and pins depend on the library digests; the latency is a constant delay and rests on one assumed frame clock.
- **Alternatives:** rewrite `default_routes` as descriptor transfers (that is `fw_route`); add a second tick of bus latency (moves every digest and still would not fix the routes).
- **Impact:** comments and tags only. No render changes.
