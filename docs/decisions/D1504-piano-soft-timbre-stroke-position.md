### D1504. Soft on a grand or upright picks a softer stroke, under the timbre opt-in

- **Status:** accepted
- **Decided by:** the session, on the orchestrator's queue (port opt-in)
- **Context:** `--firmware-piano-timbre` played the gain of mode `0x19` and left one firmware word unmodelled, noted as -3 dB.
- **Decision:** Raise the stroke position by `max(0, 40 - (T >> 1))`, capped at 200, under the same flag. The level index keeps `T`.
- **Why:** It is what the builder `0xC00AA520` does, run on the ARM, and the engine's level calls then equal the ARM's ([piano-timbre-gain](../research/piano-timbre-gain.md) s10).
- **Alternatives:** A fixed -3 dB gain: rejected, the firmware applies none. A separate switch: rejected, it is part of the same timbre.
- **Impact:** Default render unchanged. With the flag, 8 factory programs play softer strokes on their Soft grand or upright layer.
