### D1586. The master volume moves through the firmware's smoother

- **Status:** proposed (decided when the pull request is merged)
- **Decided by:** repo owner ("you can go on flipping what is validated against firmware" (translated from Portuguese)), applied by the agent
- **Context:** the engine applied the volume pedal / MIDI Volume gain as one instant step, the second largest cause in the click sweep ([click-detector](../research/click-detector.md)). The firmware smooths the gate words that CC7 writes ([master-stage-clamp](../research/master-stage-clamp.md) s8).
- **Decision:** `engine/volume_smooth.rs` runs that one-pole (0.005 per DSP pass, rescaled to the engine rate). Default on; `--legacy-master-volume-step` and `--legacy-all` step the gain as before.
- **Why:** the coefficient is read from the gate units CC7 writes and matches the oracle. A constant volume renders bit for bit as before, also after a move (the gain snaps to its target).
- **Alternatives:** a 5 ms linear ramp (rejected: `ASSUMED`); leave the step (rejected: not what the firmware does, and it clicks).
- **Impact:** default renders with a moving volume differ for some tens of milliseconds after a change. `params` click ratchet 8 to 4. The engine still applies the volume ahead of its master compressor, not at the FX1 gates (unchanged by this). `ASSUMED`: a Swell pedal in Volume function writes the same gates.
