### D1748. The LLE runs the PRU0 delay path by default

- **Status:** accepted
- **Decided by:** the owner. Their words: "pode ir dando flip no q for validado contra firmware" (flip what is validated against the firmware). Applied here to the LLE oracle only, with an opt-out.
- **Context:** without the PRU0 path a full-wet delay gives no echo and the program is silent ([lle-fx-defaults](../research/lle-fx-defaults.md) s3).
- **Decision:** `lle_engine_run` runs the path with the firmware FX routing at the firmware pass rate, a booted ARM and both FX cores. `NS4_LLE_PRU_DELAY=0` opts out. Elsewhere the default stays off without an error.
- **Why:** the program and records are the firmware's own, read at run time; block sizes, ring and frame layout are VERIFIED ([lle-pru-delay](../research/lle-pru-delay.md)).
- **Alternatives:** keep opt-in (rejected: silence is certainly wrong); give the piano bus tap configuration a delay path (rejected: it runs the FX cores on the assumed routing at half rate, so it would rest on an assumption).
- **Impact:** synth and firmware-routed piano delays return echoes in oracle renders. Piano-only full-wet programs stay silent in the default census. The block order and FX core 2's buffer offset stay ASSUMED. Supersedes D1574.
