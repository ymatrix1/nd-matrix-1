# LLE: a second piano file for the SMP (layer B)

- **Checked:** 2026-12-31 (bean `ns4-s2pn`)
- **Sources (local, never committed):** OS v1.66 ARM, SHARC images and factory bank v1.66; factory programs `Bank B/Grand EP Whl` and `Bank C/Stage Pianos 1`; `lle_census_native`, `lle_engine_run`, `tools/lle_full_census.py`.
- **Question:** which descriptors does the second piano of a program send, what does the SMP read, and can the LLE serve both files?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Both files had the same directory index

`Grand EP Whl` (layer A `Studio Grand 2`, layer B `EP9 Stockholm`), both loaded by the ARM (`--library`, `--library-second`), note 60, velocity 100: three descriptors per note, two naming strokes of A and two of B (the third pair on release). All carried `rec[-11] = 0x6E6F`.

| Device header change | `rec[-11]` | Tag |
|---|---|---|
| None | `0x6E6F` | VERIFIED (run) |
| Every unused byte from `0x20` set to its offset, type word kept | `0x6E6F` | VERIFIED (run) |
| Bytes `0xA4..0xA6` set to `11 22` | `0x2211` | VERIFIED (run) |
| Bytes `0xA6..0xA8` set to `33 44` | `0x6E6F` | VERIFIED (run) |

So the ARM copies the `u16` at header offset `0xA4` into `rec[-11]`. `0x6E6F` is the low half of the type word `onpn` that the stub writes there, so every served piano had the same index. Load and select succeeded with the other values. What a real device header holds at `0xA4` is not known (ASSUMED: a per file directory index).

## 2. What changed

- Each served piano gets `dir_index(slot) = 0x6E6F - 0x1000 * slot` in its header. Slot 0 is byte for byte what it was.
- The flash holds several files, each at `65408 * rec[-11] + 74`, with its own linear directory range. `0x1000` groups hold 512 MB, the file cap, so ranges cannot overlap (ASSUMED layout choice).
- The watcher checks a descriptor against the file served at its index.

## 3. Real data check

`crates/nord-lle/tests/smp_refill_fw.rs`, `Stage Pianos 1` (A `White Grand XL`, B `EGrand 3 Sml`), keys 48, 60, 84, velocity 100, held 3,000 ticks each:

| Measure | One piano (`Astoria Grand`) | Two pianos |
|---|---:|---:|
| Descriptors / obeying the page law | 9 / 9 | 18 / 18 |
| Files placed | 1 | 2 |
| Words compared / different | 50,560 / 0 | 88,576 / 0 |
| Strokes read / named | 9 / 9 | 18 / 18 |
| Reads outside every file, aborted chains | 0, 0 | 0, 0 |

All VERIFIED (run). The test takes the latch of each bank 3 read from the transfer log (`Transfer::latch`). Reading it from data memory after the tick, as before, reports 128 false mismatches with two files, because two files need different latch values within one tick.

The two piano case needs `arm/eeprom-two-pianos.bin` (`python tools/make_program_eeprom.py - "Stage Pianos 1.ns4p" $NS4_LLE_DIR/arm/eeprom-two-pianos.bin`); without it the test reports a skip.

## 4. All two-piano factory programs

All 34 factory programs that switch on both piano layers, `lle_full_census.oracle_config` (wet), note 60, velocity 100, on at tick 1,500, off at 9,000, 12,000 ticks, each run with both files and with layer A's file only ([data](data/lle-smp-second-piano.csv)). Host RMS is over the whole render. EMPIRICAL, one run each.

| Result, both files against layer A only | Programs |
|---|---:|
| Two files placed | 33 |
| No descriptor in either run (`Chord N Melody`) | 1 |
| Host RMS up more than 0.5 dB | 13 |
| Within 0.5 dB (layer B low or off at this note, or behind a wheel morph) | 19 |
| Down more than 0.5 dB | 2 |
| Bad descriptors | 0 |

The largest change is `Big Felt Pad Whl`, +28.35 dB: its audible piano at this note is on layer B. That is one of the two unexplained programs of [lle-piano-post-stage-29](lle-piano-post-stage-29.md), there silent in the LLE. The causes in the last two rows of the table were not traced per program (ASSUMED).

Some runs count one descriptor more than obeys the page law (for example 7 / 6): the false match of [lle-smp-refill-real-data](lle-smp-refill-real-data.md) s2.

## Implications

- The oracle plays both pianos of a program that sounds two. Census rows of these programs made before this change heard layer A only and are not comparable with new ones.
- Levels and pitch are not judged here.

## Follow-ups

- The golden `Replay` and the `smp-key` scenario still serve one file.
- The two files are bound in load order (layer A, then B). A program that reloads pianos in another order is not covered.
