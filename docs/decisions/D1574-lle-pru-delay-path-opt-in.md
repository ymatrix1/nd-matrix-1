### D1574. The LLE runs the PRU0 delay memory path, opt-in

- **Status:** superseded by [D1748](D1748-lle-pru-delay-default.md)
- **Decided by:** the orchestrating session; D1748 superseded the opt-in on the owner's flip rule.
- **Context:** The delay memory of the piano and synth FX units is moved by the ARM's PRU0 and EDMA. The LLE ran neither, so those delays returned no echo ([lle-pru-delay](../research/lle-pru-delay.md)).
- **Decision:** `NS4_LLE_PRU_DELAY=1` runs the PRU0 program read from the booted ARM over a 4 MB ring and moves the line and tap words to and from the FX cores. Default off. It needs the firmware FX routing and pass rate.
- **Why:** Running the firmware's own program leaves no law to guess; only the port between the chips is stood in for.
- **Alternatives:** Rebuild the tap, fade and glide laws in Rust from [fx-delay-pru](../research/fx-delay-pru.md) (a second model of the same program); feed the delay from the native port (the oracle would then check the port against itself).
- **Impact:** No default render or digest changes. The LLE can judge synth unit delays, and piano unit delays when the piano plays on the firmware routing (#1575).
