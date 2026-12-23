### D1308. The `TO ROTARY` bus takes the firmware Leslie opt-in (`--leslie-bus`)

- **Status:** accepted 2026-12-23
- **Decided by:** the session of PR #1308, under the owner's delegation; the owner reviews.
- **Context:** Piano / Synth layers routed `TO ROTARY` ran only the engine rotary, while the organ can run the firmware Leslie (`--leslie firmware`). 2 of 384 factory programs use the route.
- **Decision:** `--leslie-bus firmware` gives the bus its own engine-owned `FwLeslie`. It is a switch of its own, default `engine`; ring, gain and drive are shared with `--leslie`. Before / after on the two programs: RMS -20.80 to -27.77 dB (`Rotor EP`), -31.15 to -38.52 dB (`Rotor Clav`) ([leslie-bus](../research/leslie-bus.md)).
- **Why:** the processor is verified against the oracle, but how a piano or synth layer feeds it (lane, level) is ASSUMED, so D22 criterion 2 is not met. The default output is identical to `main`.
- **Alternatives:** flip the bus default (rejected, D22); tie it to `--leslie firmware` (rejected: that would change the meaning of an existing switch and add an unverified feed to it).
- **Impact:** `engine/mod.rs`, `render_opts.rs`, `to_rotary_census`; about 1.3 MB more in a reserved engine; no golden moves.
