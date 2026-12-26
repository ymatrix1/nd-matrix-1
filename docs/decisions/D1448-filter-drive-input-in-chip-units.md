### D1448. The Filter Drive stage reads its input in chip units

- **Status:** accepted
- **Decided by:** agent (synth pluck gap, named by the orchestrator session)
- **Context:** Under `--synth-filter-drive` the stage read the native sample, which carries `GAIN_PER_P16 * 0.25 = 0.4` of the chip level. A driven voice had 10 dB less second harmonic than the LLE and compressed too little or too much ([synth-pluck-drive-units](../research/synth-pluck-drive-units.md)).
- **Decision:** Multiply by the chip units (2.5 on a wave whose fitted gain is the emulator's level, corrected by the ratio otherwise) before the curve and divide after it. FM and WAVE stages take 2.5 (ASSUMED). Samples and placeholders are unchanged. The switch stays opt-in.
- **Why:** The LLE holds `+-0.175 = P[16]` in front of the stage for a pure square; the factor is that unit conversion, not a fit.
- **Alternatives:** A constant 2.5 on every path (moves sample layers with no measurement of their level). Rescale the whole voice bus (changes default renders).
- **Impact:** Only renders with the switch. LP12, LP24, BandPass, HighPass and Ladder24 follow the LLE within 0.3 dB in level. SUPER on LP24 at Drive 2 and 3 is 0.5 to 0.9 dB further from it.
