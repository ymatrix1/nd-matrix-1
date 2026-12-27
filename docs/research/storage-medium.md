# Where the sound library lives and what its reads return (`ns4-c3lg`, OQ49)

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 images; synthetic library files (`nord_lle::ffs_image`). Public: the JEDEC CFI and AMD command set conventions. Earlier: [ffs-mount](ffs-mount.md), [golden-audio](golden-audio.md) s21, `nord-arm` `machine/flash_dev.rs`.
- **Question:** Which storage medium holds the factory piano files, and what do the lookup `0xC0096264` and the read `0xC0094EA0` return?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Medium

| Fact | Tag |
|---|---|
| The ARM reaches the flash only through the sample DSPs' external bus (bank 2 address latch, bank 1 command and data), for the SY and the SMP | VERIFIED (`flash_dev.rs` table) |
| The driver sends the CFI query (`0x98`), autoselect (`0x90`), the `0xAA` / `0x55` unlock and reset (`0xF0`), and reads the `QRY` table | VERIFIED (boot log, `sy_flash_ffs.rs`) |
| CFI with the AMD command set is a parallel NOR flash interface, not NAND (no page read command pair) and not SPI | by the JEDEC CFI definition |
| So the medium is parallel NOR flash behind the DSPs; piano files are on the SMP's two block tables (8080 and 112 blocks, [ffs-mount](ffs-mount.md) s10.4) | VERIFIED for the driver; that the board's chips are what the driver talks to is not checked on hardware |
| Part number, size and number of chips | ASSUMED (no Stage 4 service manual, OQ52) |

## 2. Return values

Test `crates/nord-lle/tests/ffs_read_result.rs` (`NS4_LLE_DIR` with `arm/eeprom-sample.bin`), one synthetic file mounted on the first SMP table:

| Call | Entry | `r0` | Flash reads | Tag |
|---|---|---:|---|---|
| lookup `0xC0096264` | exists | 0 | | VERIFIED |
| read `0xC0094EA0`, 64 bytes at `0x400` | exists | 0 | through the SMP flash read service, bytes equal the file | VERIFIED |
| lookup, read | missing | 6 | none | VERIFIED |

So the `r0 = 0` captured on every call of [a52-library-bind](a52-library-bind.md) means success. The harness stub `machine/library.rs` answers 1 for a missing entry; the firmware answers 6. Both are non zero.

## Implications

- The "Flash, ASSUMED" statement of OQ49 and `ns4-c3lg` is replaced by the driver evidence above.

## Follow-ups

- A board photo with the flash part numbers (OQ52).
