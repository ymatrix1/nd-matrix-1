### D1371. The Amp drive tables are read from the OS update file; without it the Amp takes the engine drive

- **Status:** proposed 2026-12-23
- **Decided by:** pending (the repo owner)
- **Context:** `fx/fw_drive_tables.rs` (class C, D128) held 1,283 words of the PNO image. The firmware Amp is the default for Twin, JC and Small (D22).
- **Decision:** `fx/drive_image.rs` reads the words from the user's file when an FX chain is built. Without a file the Amp and the clean drive take the engine drive and cabinet.
- **Why:** With the file the render is byte identical and no firmware word stays in this module. The engine path already exists.
- **Alternatives:** Stand-in curves (still not identical, and new invented data). Keep the tables until the first-run file step exists (D1161).
- **Impact:** Without the file the Amp is 6 to 24 dB louder RMS on a two tone signal, and CI no longer runs the Amp oracle comparisons. [effects-and-routing](../specs/effects-and-routing.md), `tools/fw-derived-baseline.txt` shrinks by one.
