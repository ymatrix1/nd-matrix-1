### D1509. The Modern UI Effects bay edits and shows the selected tab's chain

- **Status:** proposed.
- **Decided by:** pending owner review of pull request 1509.
- **Context:** The GUI audit (pull request 1498, area D) found that Mod, EQ, Delay and Reverb knobs wrote all seven chains from one set of values, so a load left them stale and the next turn overwrote every layer.
- **Decision:** The bay binds to the chain view of the selected slot and sends per-slot `FxEdit`s. Comp gets an ON button and stops writing the master bus. The gain reduction meter, which drew the knob value, is removed.
- **Why:** The tabs, GROUP and GLOBAL already name a slot; the hardware has one Compressor per layer.
- **Alternatives:** Keep the all-chain writes and refresh the knobs on load (rejected: tabs stay meaningless). Feed a real gain reduction to the meter (needs engine telemetry; later).
- **Impact:** UI and plugin readback only. No DSP or default change.
