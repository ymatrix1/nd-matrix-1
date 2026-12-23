### D1401. The delay's two extra loop frames are ported behind an opt-in switch

- **Status:** accepted
- **Decided by:** Claude (session FX validation), on the orchestrator's WP4 request
- **Context:** An end to end null of the engine delay against the routine port showed the first echo matching and every repeat two frames further out ([fx-delay-routine-null](../research/fx-delay-routine-null.md)).
- **Decision:** `FirmwareFx::delay_loop_latency` (`--fx-delay-loop-latency`), off in every preset: on the piano unit the feedback takes the taps of two frames ago. Synth and organ units are not checked and are left alone (OQ97). The routine is not run as one block in the chain; its parts plus this switch null against it.
- **Why:** The parts are already in the chain at any host rate. Running the routine itself would add two frames of latency to the whole signal and need its words made for the host rate. The default flips belong to the flips session.
- **Alternatives:** Run `FwDelay` as a stage (latency, rate conversion); shorten the written delay instead (moves the first echo, which already matches); ignore the two frames (the null then fails from the second echo).
- **Impact:** `fx/fw_delay_loop.rs`, `fx/delay.rs`, `fx/firmware_fx.rs`, [effects-and-routing](../specs/effects-and-routing.md). Default render unchanged. At 48 kHz the fractional read costs 0.3 dB a repeat at 10 kHz.
