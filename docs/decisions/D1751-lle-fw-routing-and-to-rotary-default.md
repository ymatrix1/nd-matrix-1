### D1751. The LLE takes the firmware FX routing and the To Rotary loop by default

- **Status:** accepted
- **Decided by:** the owner. Their words: "pode ir dando flip no q for validado contra firmware" (flip what is validated against the firmware). Applied here to the LLE oracle only, with an opt-out.
- **Context:** on the assumed routes organ (Vox) and synth programs are silent in `lle_engine_run`, and piano To Rotary programs are silent in the census ([lle-fx-defaults](../research/lle-fx-defaults.md) s4).
- **Decision:** `lle_engine_run` uses the firmware routing when the images carry every chip of the plan and no option needs the assumed routes; `--fx-routing assumed` opts out. The census runs the To Rotary loop unless `NS4_LLE_TO_ROTARY=0`. With the routing default, a run that has a booted ARM and both FX cores also gets the PRU0 delay path (D1748; `NS4_LLE_PRU_DELAY=0` opts out). `lle_golden` and the library default routes are unchanged.
- **Why:** the routing is read from the images' DMA descriptors, the assumed routes are not. Each of these programs is silent without it. The ring pairing, the timing and the FX to PNO wire stay ASSUMED.
- **Alternatives:** keep both opt-in (rejected: silence is certainly wrong); flip `lle_golden` too (rejected: it loses the replay matrix and moves every pin).
- **Impact:** `lle_engine_run` digests without `--fx-routing` change, and timing figures taken without it now include the routing, twice the FX passes and the PRU0 delay path. Tools that call the binary without `--fx-routing` or a stand-in option get the new wiring. Amends the default of D482.
