### D1355. LLE program store from a local template, OLED from the firmware frame buffer

- **Status:** proposed 2026-12-23
- **Context:** Gate 3a needs a `.ns4b` program in the ARM0 EEPROM store and the real screens. The store directory entry is not decoded, and `nord-arm` only counts the display bytes on CS2.
- **Decision:** Replace the record of a one-program image the user builds locally with `tools/arm_store.py`; copy the display objects' frame buffers, found by a probe on the flush entry. Both are opt-in.
- **Why:** the record holds the `.ns4p` bytes under the same CRC-32, so no field or directory has to be guessed; the mirror needs no change in `nord-arm`.
- **Alternatives:** write the directory ourselves (not decoded); call the firmware's `fsWrite` per program (key format not decoded); model the OLED controllers from the CS2 stream (needs a `nord-arm` change, owned by other work).
- **Impact:** `nord-lle` `program_store.rs`, `display.rs`; one program per boot; a copy can show a half drawn frame. Default audio and digests unchanged.
