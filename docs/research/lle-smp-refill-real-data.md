# LLE SMP page refill with real data

- **Checked:** 2026-12-29
- **Sources (local, never committed):** OS v1.66 ARM and SHARC images (container fnv1a64 `5fd75f195e3671be`), factory bank v1.66, `Piano/Grand/Astoria Grand Lrg 6.1.npno`, an EEPROM holding the `Astoria Grand` program (the default `Studio Grand` store gives the same counts), the boot log of `tools/arm_bulk_tables.py capture`.
- **Question:** the engine's SMP page refill (`ns4-pnoc`) had only synthetic tests. With the booted ARM and a factory piano, does the SMP chip get the file's words, from the strokes the ARM names, as a held key moves through its pages?

## 1. Test

`crates/nord-lle/tests/smp_refill_fw.rs` (needs `NS4_LLE_DIR` and the bank). Keys 48, 60 and 84, velocity 100, each held 3,000 ARM ticks; the piano is bound at tick 200 and served to the SMP as flash. After each tick it walks the new external-port transfers of the SMP core, applies the bank 2 latch, and compares, for each data memory address written in that tick, the last word written with the file (a word overwritten within the same tick is not compared). The test requires the set of strokes read and the set named to be equal.

| Measure | Value | Tag |
|---|---:|---|
| Descriptors / obeying the page law | 9 / 9 | VERIFIED (run) |
| Files placed | 1 | VERIFIED (run) |
| Words compared with the file (last per address and tick) / different | 50,560 / 0 | VERIFIED (run) |
| Strokes read / named by a descriptor | 9 / 9 | VERIFIED (run) |
| First byte read of every stroke, from its file offset | 2 (behind the page header word) | VERIFIED (run) |
| Most 2,044 byte pages read of one stroke | 7 | VERIFIED (run) |
| Reads outside the file, aborted chains | 0, 0 | VERIFIED (run) |

Mutations of the flash model, each run once:

| Mutation | Result |
|---|---|
| Every read one word late | 58,464 words differ |
| File placed `3 * 1022` words early | every stroke is first read at byte 6,134: the test fails |

The second mutation passed before the start-of-stroke check: words and stroke names alone do not see a misplaced file.

## 2. A descriptor that is not one

An exploratory run of keys 36, 48, 60, 72, 84, 96 (4,000 ticks apart) counted 18 descriptors and 17 obeying the law. The other one is at `DM 0x92879`: `rec[-11] = 0x9A9C` (the file's is `0x6E6F`), `rec[-10] = 0xA8CC`, value 45,190, which equals the frame count of stroke 497 (page 39,256). The other 17 are at `0x9283F`, `0x92875` and `0x930AF`, all `0x9283F + 54 n`; `0x92879` is not. Reading: the detector matched a value that happens to equal a frame count, and the page law rejected it (ASSUMED; the message's real meaning was not traced). No file was placed for it.

## Implications

- The refill path delivers the file unchanged on real data. It does not show that the audio is the instrument's: levels and pitch are covered by other notes.
- `descriptors > law_ok` alone is not an error.

## Follow-ups

1. One `.npno` is watched. Done since: a second file is served ([lle-smp-second-piano](lle-smp-second-piano.md), bean `ns4-s2pn`).
2. The spec (`lle-engine.md`, section SMP page refill) still says the refill is tested synthetically; it is left to after pull request 2014, which edits that file.
