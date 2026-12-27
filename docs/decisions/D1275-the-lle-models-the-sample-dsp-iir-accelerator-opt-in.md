### D1275. The LLE models the sample DSP's IIR accelerator, opt-in

- **Status:** accepted 2026-12-23. The default in `lle_engine_run` is changed by [D1768](D1768-lle-piano-through-the-post-stage-by-default.md).
- **Decided by:** task from the repository owner (an audio comparison for the piano filters).
- **Context:** The piano rocker filters run on the IIR accelerator of the sample DSP (ADSP-2148x). The LLE did not model it, so the native filter (D1259b) had no audio comparison.
- **Decision:** `core::periph::IirAccel` implements the registers, chain DMA and transposed direct form II of the ADSP-214xx hardware reference. It is off by default (`NS4_LLE_IIR_ACCEL=1`, `--iir-accel`). With it on, the golden harness reads the filtered pair `DM(0xB2053)` in place of the voice bus `DM(0x9404E)`.
- **Why:** The bus tap reads before the filter. With the model the ARM's own row plays, and LLE and native agree within 0.52 dB at 48 kHz over 16 filter modes ([smp-iir-accelerator](../research/smp-iir-accelerator.md)).
- **Alternatives:** On by default (rejected: the coefficient load length is ASSUMED, OQ95, and pins would change). Apply the ROM row in the harness (rejected: it would not run the sample DSP code). Read the post stage ring (rejected: its gate closes after about 2,300 frames).
- **Impact:** No default change (D22) and no native code change. Golden pins are unchanged with the switch off. The model is not measured on silicon.
