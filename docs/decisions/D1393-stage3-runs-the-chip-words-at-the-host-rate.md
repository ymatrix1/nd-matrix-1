### D1393. `--synth-stage3` runs the chip's cutoff and resonance words at the host rate

- **Status:** proposed 2026-12-23 (decided when the PR is merged)
- **Decided by:** task from the coordinating session of the repository owner's synth work; the merge decides.
- **Context:** the opt-in stage was fed `R` at the host rate, the fitted `Lp12` cutoff factor and the default resonance position, and was 0.4 to 7.0 dB rms from the full emulation.
- **Decision:** the stage takes the chip's `R` and position, runs twice per host sample with both frequencies mapped to `2 fs`, keeps the chip's `kc`, and reads no fitted factor. The switch stays opt-in.
- **Why:** at `2 F` the equations match the emulation within 0.08 dB rms; the port is within 0.0 to 1.7 dB rms on eight of nine settings (re-measured, see the correction in the note) ([synth-filter-t3](../research/synth-filter-t3.md) section 5).
- **Alternatives:** run the stage once per sample with mapped frequencies (the resonance word leaves the tables at high settings). Resample the voice to `2 F` (cost, no evidence it is needed).
- **Impact:** default renders unchanged. Renders with `--synth-stage3` change on raw type 3 layers.
