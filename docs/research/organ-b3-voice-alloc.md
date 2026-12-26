# B3 voices: partial order, contact delays, percussion trigger

**Checked:** 2026-12-24
**Sources (local, never committed):** the OS v1.66 update file, `target/fw_unpacked/bank0_{CODE,SRAM}.bin`, the booted ARM harness, ARM listings read in a scratch directory, the v1.68 update file (table positions and the golden test only).
**Question:** OQ18 and [b3-stage-fw](b3-stage-fw.md) leave the "per press voice slot jitter" of the B3 stage undecoded. What decides which voice each partial takes and when it starts, and can the stage do the same?

## Answer

Nothing is random. The B3 (model 0) uses the Bass object's routines ([organ-bass-allocator](organ-bass-allocator.md)): the voice pool, the envelope tables and the contact delay table. The order of the drawbar partials of a key-down comes from a firmware table, indexed by the call counter. The port (`organ/b3_key_alloc.rs`, Python `tools/organ_b3_alloc.py`) writes what the ARM writes. It is opt-in (`--b3-voice-alloc on` with `--b3-processor on`).

## 1. Routines

| Address (v1.66) | Role |
|---|---|
| `0xC00BF890` | key-down of one item (drawbars, then percussion) |
| `0xC00BF610` | key-up of one item |
| `0xC00BEA08` | one partial: voice choice and voice words |
| `0xC00BAAE4` | gain word of an item (soft clip of its sum) |
| `0xC00AFC18` | percussion trigger voice |

## 2. Data

| Data | Where | Note |
|---|---|---|
| partial order of the drawbar item | `0xC02B0EE8`, 17 rows of 9 words, row = `calls % 17` | every row is a permutation; `calls` counts item key-downs (percussion included) |
| contact delay | `0xC027B940`, row `calls % 17`, column = index among sounding partials | the Bass table |
| release delay | `0xC02B048C`, column = index among sounding partials; key-up keeps entry order | a second row is used when the routine's third argument exceeds `0x384`; MIDI release velocity 127 gives 656, so it is not ported |
| drawbar wheels | window position + 24 (`b3-fw-keys.csv`) | equal to the booted ARM item for keys 24..=108 |
| drawbar taper | the key taper table (`b3_key_taper.rs`) | equal for keys 24..=108 |
| drawbar level | `[0,3,6,13,22,39,62,87,127]` per position | |
| percussion wheels | `fold(key)` and `fold(key + 7)`, folded by octaves into 24..=102 | equal for all 128 keys |
| percussion taper | the percussion weight table (`b3_perc_weights.rs`) | equal for all 128 keys |
| percussion levels | `[127, 0]` (2nd) or `[0, 127]` (3rd); unchanged by soft and fast | |
| percussion gain | `0xC02AFF88`: 15 shifts and 15 bases, segments of `2^21`, `0x75FE00` above | the drawbar item uses the Bass table |

The ARM numbers generator wheels as MIDI note - 12.

## 3. Percussion item

| Behaviour | Value |
|---|---|
| partial order | entry order (not the table) |
| contact delay | the table's delay + 100 ticks of 24 kHz |
| first key while no percussion key is held | one extra voice: next attack entry, no delay, ring word `0xB32E7`, level `2^16`, bus `0xB45B6`, then gate `DM 0xB44C2 = 0` |
| after the last key-up | gate `0x34000000` |
| output bus, window, gain word | `0xB45B2`, `0x95241`, `0xB44CB` |

## 4. Verification

`tools/arm_b3_alloc_oracle.py` compares every PNO write and the 20 voice records on random MIDI keys (36..96, random velocities), percussion off, 2nd and 3rd harmonic, drawbars `888888888` and `803006040`, then changes a drawbar under the held keys and compares the window and gain words. The model takes wheels, tapers and levels from the OS file, not from the ARM's memory.

```bash
uv run --with unicorn --with capstone python tools/arm_b3_alloc_oracle.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin KEYDOWN.snap \
    --drawbars 888888888 803006040 --percussion off second third --seeds 1 --length 50
```

Run of 2026-12-24 (v1.66): 50 events per case, then a drawbar change under 4 held keys. Writes, voice records and the words after the change are equal in all six cases.

| Drawbars | Percussion | Writes | Words after the change |
|---|---|---|---|
| 888888888 | off / 2nd / 3rd | 5189 / 5966 / 5966 | 17 / 22 / 22 |
| 803006040 | off / 2nd / 3rd | 2619 / 3351 / 3351 | 17 / 22 / 22 |

| Check | Status |
|---|---|
| key-down and key-up writes and voice records | VERIFIED (run) |
| windows and gains after a drawbar change under held keys | VERIFIED (run) |
| Rust port against the ARM's fixed script, v1.66; same result with the v1.68 file | VERIFIED (`b3_key_alloc_tests.rs`, needs the file) |
| percussion harmonic change or switch-off under held keys | ASSUMED |
| reset of the voices when the stage stops | ASSUMED (ours) |
| output of the stage against the oracle pass, sample for sample | not checked |

## Implications

- The captured voice records (`b3-voice-slots.csv`) and the replayed window words are not needed when the switch is on.
- A flip needs a listening or line check of the stage output with the switch on; the writes are checked, the audio is not.

## Follow-ups

1. Periodic tonewheel leakage on the B3 windows (`0xC00BD9E0`): ported for the Bass only.
2. Line and sample check of `--b3-voice-alloc on` against `sharc-pass` with the same words (bean `ns4-b3sc`; needed before a flip).
3. Poly percussion: the ARM path read here is single trigger.
