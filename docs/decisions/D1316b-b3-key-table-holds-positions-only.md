### D1316b. The B3 key table holds window positions only

- **Status:** accepted
- **Decided by:** coordinating session's review (D20 / D128 block) applying the owner's rule that no firmware table is tracked
- **Context:** The values of `docs/research/data/b3-fw-keys.csv` were the firmware's key taper and percussion key weight tables times `127 / 2^19` (and a quarter of that for the step of `S`), bit exact in every cell ([organ-dry-gap-by-model](../research/organ-dry-gap-by-model.md)).
- **Decision:** The file keeps `key,footage,window,index` for windows 1 and 2. The B3 and B3 Bass stages compute the values from the user's OS update file, read with the rest of the stage image (`organ/b3_fw_key_tables.rs`). `tools/organ_b3_fw_keys.py build --positions` writes that form.
- **Why:** D128. The stages already needed the file, so nothing that played before is lost, and the renders are byte identical.
- **Alternatives:** Keep the values as derived data (they are the tables in another encoding). Rewrite the Git history (a destructive change to a shared branch, the owner's call).
- **Impact:** Tests of the real values skip without the OS file, so CI checks the key state on made up tables only. The former values stay in Git history. `b3_perc_fw.rs` still holds the percussion weights as source constants and was not touched here.
