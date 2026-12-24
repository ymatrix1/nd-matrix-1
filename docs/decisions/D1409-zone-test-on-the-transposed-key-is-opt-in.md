### D1409. The zone test on the transposed key is opt-in

- **Status:** accepted
- **Decided by:** the orchestrator task WP8 (e), on behalf of the owner
- **Context:** The firmware tests split and KB zones with the profile-transposed key. The engine tests the pressed key.
- **Decision:** `--zone-transposed-key` makes the engine test the key shifted by its effective transpose. It is off by default.
- **Why:** With a transposed program and a split, keys next to the split change layer, so the default needs the owner's approval (D22).
- **Alternatives:** Change the default at once; leave TD-13 as it is.
- **Impact:** No default change. ASSUMED: the effective transpose equals the firmware's profile transpose, whose source cells are not decoded. The virtual channel map stays open (TD-13).
