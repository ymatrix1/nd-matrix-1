### D1911. With the library served as flash, the SY chain reads that flash

- **Status:** accepted
- **Decided by:** the session agent, under the task to close the open boxes of `ns4-lle4`. Behaviour changes only with the opt-in `NS4_LLE_FLASH_IMAGE`.
- **Context:** the opt-in served the library to the ARM only. The firmware named its own blocks and the SY read nothing there, or the harness bound a file in place of the firmware.
- **Decision:** the SY's external-port chain reads the same `LibraryFlash` through a read-only backing. No sample is bound and the SY service feed is on.
- **Why:** it is the board's arrangement, one flash read by both sides. Evidence: [sy-library-flash](../research/sy-library-flash.md).
- **Alternatives:** load the files into the chain's sparse memory (about 134 million words); bind by name from the program as before (not the firmware's own load).
- **Impact:** `epchain.rs`, `sy_library.rs`, `lle_engine_run`. Default runs are unchanged. Digests of runs with the opt-in change.
