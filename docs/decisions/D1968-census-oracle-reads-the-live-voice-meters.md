### D1968. The census oracle runs its pianos with `--live-return`

- **Status:** proposed 2026-12-28 (decided when pull request 1968 is merged).
- **Decided by:** the agent working bean `ns4-t6qa`; the merge applies it.
- **Context:** the ARM reads the SMP voice meters at note off. The census oracle did not pass `--live-return` (D1493), so the read was answered 0 and its piano key-up played at the loudest level, 7.7 to 15.7 dB over the held note on `Velvet Grand` ([lle-live-return-piano-keyup](../research/lle-live-return-piano-keyup.md)).
- **Decision:** `lle_full_census.oracle_config` passes `--live-return` to every run that binds a piano. `NS4_LLE_LIVE_RETURN=0` opts out and the oracle stamp names the switch. `lle_engine_run` and `LleEngine` keep the layer off.
- **Why:** the key-up then follows the running DSP, as the engine does since D1912, with no change before note off. Runs without a piano have no measured need for it.
- **Alternatives:** turn the layer on by default in `lle_engine_run` (rejected for now: it changes every harness and only the piano reads are checked; D1493 stays); feed only the meter words (rejected: a second path beside the layer that already fetches them).
- **Impact:** census release and tail values of piano programs change, so renders made before are not reused. `tools/score_cache.py` keys change for piano rows. No engine sound changes.
