# The SY reads each program's samples through its own chain

- **Checked:** 2026-12-27 (sections 2 to 5), 2026-12-26 (section 1), OS v1.66, release build.
- **Sources (local, never committed):** OS v1.66 images, the factory library `.ns4b` (RevK v1.66), the 113 factory programs with a SAMPLE layer, `lle_engine_run`.
- **Question:** bean `ns4-lla7`: can the SY's external-port chain deliver each program's own samples from the user's library, in place of the decoded PCM feed and the staging fill?

Tags follow `.agents/rules/provenance-in-code.md`. Addresses, counts and derived values only.

## 1. The address the ARM names is a word of the laid out file

Flash content as `ffs_image` lays a file out: a 12 byte head (length and two zero words), then the sample device file (`sample_bind::sample_device_image`). Words are big endian. The data start word of a stroke (`\0stk` header `+0x12`) is 32 words further in this layout (EMPIRICAL, all 47 strokes of one file), so the whole file loaded at its first block is enough, with no placement per note.

## 2. The directory is a block table, so several files fit in one flash

A voice record holds a block (`+0x0A`), a position (`+0x0B`) and a read offset (`+0x13`). With pages of `0x3FE0` words:

`word = block x 0x3FE0 + position + offset`

The stand-in directory used to hold one pointer per file, so file `i` got blocks from `i` on and the files overlapped.

| Fact | Status |
|---|---|
| A file moved `n` slots up in the directory's pointer table moves its voices' blocks by `n`. Entry id, block count word and file size do not | EMPIRICAL (`Soul Bass Split`, run with each changed in turn) |
| So the table has one pointer per flash block: a file takes `ceil(words / 0x3FE0)` slots (`sample_bind::flash_blocks`) and its blocks start at its first slot | EMPIRICAL (section 4) |
| Block data is `0xFF80` bytes, `0x3FE0` words: the device object holds `0xFF80` next to the `0x10000` block size | EMPIRICAL (one read of the object) |

## 3. The chain needs the flash latch

The ISR keeps 23 bits of the flash word address (`off = r2 & 0x7FFFFF`) and writes the bits above them to a bank 2 latch before each bank 3 read ([dsp-flash-dma-model](dsp-flash-dma-model.md), VERIFIED listing). The model stored the latch write and ignored it. With one file no voice passed page 511, so nothing showed. With three samples (`Str Big Band II`) a voice at page 516 read page 4 of another file and the unpacker never returned (`interrupt 17 not finished`). `core/periph/epchain.rs` now takes the upper bits from the latch.

## 4. Every factory sample program

Each of the 113 programs, no `--sample`, one note (60, velocity 100), 4,000 ticks, effects off. Every voice start's `word - 32` was compared with the strokes of the file of its blocks.

| Result (EMPIRICAL) | Count |
|---|---:|
| Programs run, faults | 113, 0 |
| Sample ids with no file in the library | 0 |
| Voice starts on a stroke's data start | 209 |
| Voice starts on the stroke's Fast Atk start (5 programs) | 9 |
| Voice starts anywhere else | 0 |
| Programs with no voice in the window (`B3 Old Forest`, `Momentum Whl`, `Grand Vibra Bs`, `Unclocked Pad`), not traced | 4 |

Fast Atk programs start at the frame word the stroke names at `+0x1B` (for `Breath Pad` 7,057 and 5,072 words past the stroke start). The chain follows it; the PCM feed plays from the recording's start.

## 5. The sample ids, and the chain against the PCM feed

The booted ARM holds the sample id of synth layers A, B, C at `0x90FCEE64 + 0x2040 x layer` (EMPIRICAL: found by value on `Acoustic Guitar`, `Pillow Fight`, `Soul Bass Split`; the structure is not decoded). The id is the name hash of the `.nsmp4`, so `lle_engine_run` without `--sample` takes each file from the user's library (`sample_resolve`). On the six programs below that gives a WAV byte-identical to passing the files by hand (EMPIRICAL).

Firmware routing, effects off, 14,000 ticks, note 60 from tick 1,500 to 9,500. Host output, chain against `--sy-pcm-feed`:

| Program | Sample layers | Chain against PCM feed |
|---|---|---|
| Acoustic Guitar, Soul Bass Split, Pillow Fight, Glass Pad, Hangar Choir | A; A B C; B C; B; B C | no sample differs by more than `1e-5` |
| Breath Pad (Fast Atk) | A B | differs from frame 2,748: the two start at different frames |

## Limits

- The ARM still has no storage model: the bind is the stand-in of `BindAtArm`, and the flash holds only the bound files, one after another from block 0. The real placement on a keyboard is not known.
- Loops past a stroke end were not compared with the native sample engine or a recording (OQ104).
- Sample rows of the census were not re-measured with these defaults.
- The sample id address holds for OS v1.66 only, like the layer table (`sample_bind::LAYER_TABLE`).

## Follow-ups

- Compare the chain's frame words with the native sample engine (`ns4-lla7`, criterion 2).
- Re-run the sample rows of the full-sound census.
