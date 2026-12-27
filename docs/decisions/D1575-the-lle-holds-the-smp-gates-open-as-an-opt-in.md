### D1575. The LLE holds the SMP post stage gates open as an opt-in stand-in

- **Status:** superseded by [D1768](D1768-lle-piano-through-the-post-stage-by-default.md)
- **Decided by:** the agent of this task, under the orchestrator's instruction to record real decisions and change no default.
- **Context:** On the firmware routing the piano reaches FX through the SMP transmit ring. The ARM's settle job writes 0.0 to the four post stage gates before any key, so mixed programs rendered without their piano ([lle-mixed-program-piano](../research/lle-mixed-program-piano.md)).
- **Decision:** `lle_engine_run --smp-gates TICK` writes 1.0 to `0x9403E`, `0x94042`, `0x94046` and `0x9404A` at `TICK`. The census and layer tools use it only with `--mixed-piano`. Default off.
- **Why:** 1.0 is the value the ARM's own boot writes. The piano then plays through the post stage and the firmware routing in the same run as the other engines, matching the bus tap render in shape (correlation 0.9997).
- **Alternatives:** Use the bus tap with the assumed routing and sum two runs (rejected: two scales, no shared FX, and the tap reads 6.02 dB higher). Trigger the ARM object's start method by a guest call (rejected: it held for about 1,000 frames and stopped the SMP's posts, [golden-audio](../research/golden-audio.md) s22). Wait for the firmware path (rejected: not found, the oracle stays incomplete).
- **Impact:** Mixed programs can be compared in full. Such rows carry the `smp_gates_stand_in` flag. Finding the real path remains open (OQ50, bean `ns4-d83b`).
