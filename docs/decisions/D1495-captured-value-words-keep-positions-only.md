### D1495. Captured value words keep positions only

- **Status:** proposed
- **Decided by:** not yet decided (the owner asked for the rule; the form below is for review on the PR)
- **Context:** After #1328 eight files of `docs/research/data/` still held words captured from the firmware that are table values of the OS update file or computed from them. D128 files `keydown-*` and `bass-state` under class D, and the Bass real path captures under no class.
- **Decision:** (1) A captured CSV whose values are firmware table values, or products of them, is class C whatever tool recorded it: it keeps positions only (key, window, index, address) and the code computes the values from the user's update file (`NS4_WAVE_TABLES`). (2) A law the ARM computes from a few literals (the Bass drawbar levels) is written as a closed form (D20), checked by a hash of the former captured values. (3) Tests pin a hash of the removed values, not the values, and fail when a value column comes back.
- **Why:** The values are the vendor's tables in another encoding, and the file the user already has holds them.
- **Alternatives:** Keep them as our own measurements (rejected: the values are not independent of the tables); hold the CSVs only locally (rejected: the positions are useful and carry no values); read the level literals from the file (possible, not needed under D20).
- **Impact:** `organ/b3_bass_tables.rs` reads the partial taper; `bass-real-levels.csv` is removed. Default renders do not change (`render_hash` equal with and without the file). Git history still holds the old values (owner's decision, D128). Bean `ns4-vw7c`; further files follow in their own PRs.
