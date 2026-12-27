### D1744. The LLE runs the FX chip's FIR0 by default

- **Status:** accepted
- **Decided by:** the owner. Their words: "pode ir dando flip no q for validado contra firmware" (flip what is validated against the firmware). Applied here to the LLE oracle only, with an opt-out.
- **Context:** without the FX chip's FIR0 the synth cabinets lose the older half of their taps, and the seven factory Amp Sim programs read as large gaps ([lle-fx-defaults](../research/lle-fx-defaults.md) s2).
- **Decision:** `lle_engine_run` shares the FIR0 between the two FX cores when both are loaded. `NS4_LLE_FX_FIR=0` opts out. The bus hook declares its two nodes, so `--dsp-threads` is allowed. `lle_golden` stays opt-in.
- **Why:** the chain and its kick are read from the FX images (VERIFIED), and the colour gap of the Amp programs falls by 8 to 18 dB.
- **Alternatives:** default in `lle_golden` too (rejected: the switch enters the fingerprint, every local pin would move); keep refusing threads (rejected: a default must not break `--dsp-threads`).
- **Impact:** oracle renders with synth Amp Sims change. `--no-arm` runs and the piano bus tap rows of the census get it too when both FX cores are loaded. Census stamps record the effective value. Supersedes D1454. That the chain finishes before the next pass stays ASSUMED.
