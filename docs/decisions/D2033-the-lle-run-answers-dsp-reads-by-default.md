### D2033. `lle_engine_run` answers the ARM's DSP reads from the running cores by default
- **Status:** proposed
- **Decided by:** none yet (proposed in pull request 2033)
- **Context:** The layer of D1493 was opt-in. Without it the SMP voice meters read 0 and the piano key-up plays at the loudest level. FX reads were never served: their address was not resolved to a core.
- **Decision:** `lle_engine_run` turns the layer on whenever it has a booted ARM with a known OS; `NS4_LLE_LIVE_RETURN=0` opts out. The library and `lle_golden` stay off. `resolve` applies the `0x28000000` alias to comm 0 (FX) as it does to PNO and ORG.
- **Why:** It is the oracle that measurements are taken with. In the runs checked the served words equal the cores' data memory, and the one audible change is the piano release ([lle-dsp-read-back-default](../research/lle-dsp-read-back-default.md)).
- **Alternatives:** Keep it opt-in (every caller must remember the flag). A synchronous read inside the ARM hook (more code, no difference measured). Turn it on in the library too (moves the golden pins).
- **Impact:** Oracle output changes by default: piano releases, and ARM state where a read was 0 before. Old renders without `--live-return` are not comparable on those.
