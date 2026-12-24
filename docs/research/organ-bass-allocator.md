# B3 Bass: voice allocator and key-up records

**Checked:** 2026-12-23
**Sources (local, never committed):** the OS v1.66 update file, `target/fw_unpacked/bank0_{CODE,SRAM}.bin`, the booted ARM harness, ARM listings read in a scratch directory, the v1.68 update file (table positions only).
**Question:** which DM words does a real B3 Bass key-down and key-up write, which voice does each partial take, and can the opt-in stage write the same?

## Answer

Yes. The stage now runs a port of the ARM's two key routines (`organ/b3_bass_alloc.rs`), and the same model in Python (`tools/organ_bass_alloc.py`) writes what the ARM writes, word for word and voice record for voice record.

## 1. Routines

| Address (v1.66) | Role |
|---|---|
| `0xC00BACE8` | note method of the Bass object: two items, 16' (2 partials) and 8' (6 partials) |
| `0xC00BF890` | key-down of one item |
| `0xC00BF610` | key-up of one item |
| `0xC00BEA08` | one partial: voice choice and voice words |
| `0xC00BAAE4` | gain word `G` of an item (soft clip of its sum) |
| `0xC00BDC2C` | level update from the 16' and 8' drawbars; rewrites the sums of held keys |
| `0xC00BD9E0` | periodic tonewheel leakage into the window words (s5) |

## 2. Tables

All in the ARM image (`bank0_CODE`, byte offset = address - `0xC0000000`). The Rust loader reads them at setup from the user's file and finds them by content hash (`organ/b3_bass_tables.rs`); in v1.68 all eight sit `0x368` later, byte identical.

| Offset (v1.66) | Shape | Use |
|---|---|---|
| `0x27B7FC` | 103 pairs of bytes `(c, b)` | generator weight of a wheel |
| `0x2B04D4` | bytes | curve over the number of held writes on a wheel |
| `0x27B940` | 17 rows of 9 u32 | contact delay of the partials, in ticks of 24 kHz |
| `0x2B048C` | 9 u32 | release delay per partial |
| `0x2A82A0` | 7 entries of 5 u32 | attack envelopes: offset, length, byte mask, scale index, shift |
| `0x2A832C` | 15 entries of 5 u32 | release envelopes |
| `0x2A84F0` | 10 u32 | level scale of a voice |
| `0x2B0004` | 15 i32 shifts and 15 u32 bases | segments of the `G` soft clip |

## 3. Rules

**Voices.** A pool of 20, shared by both items and every key.

| Case | Voice taken | Tag |
|---|---|---|
| Key-down or key-up, a voice already holds `(item, key, partial)` | that voice | VERIFIED (run) |
| Otherwise, a voice is finished (`now > end`) | the first one | VERIFIED (run) |
| Otherwise | the one with the newest allocation (the first of equal ones) | VERIFIED (run) |
| Key-up while the voice's attack has not started (`now < start`) | no release voice: only its bus word goes to idle `0xB33C2` | VERIFIED (run) |

**Time.** `start = now + delay / 2`, `end = start + length`. The key-down delay comes from row `calls % 17` of the contact table, where `calls` counts item key-down calls (two per key, also for a key that is already held); the column is the index among the item's partials with a nonzero level. The key-up delay is the release delay of that index. Attack and release envelopes each have a round robin counter, incremented before use.

**Words of one voice**, in write order (`v` = voice, `A0..A4 = 0x954E6 + 10 (v >> 1) + (v & 1) + {0, 2, 4, 6, 8}`, `B = 0x9559C + v`, `C0, C2, C4 = 0xB4246 + 6 (v >> 1) + (v & 1) + {0, 2, 4}`):

| Word | Value |
|---|---|
| `A4` | idle `0xB33C2` |
| `C0`, `C4` | byte mask, `shift + 8` |
| `A3` | `0xB32E8 + wheel` |
| `A1` | `0xB33DE - 1 + offset + length` (release: `0xB3660`) |
| `B` | `-(delay / 2 + length / 2)` |
| `A2` | `-((level * scale) >> 8)` as a `2^-23` float; `level` is negative on a release |
| `C2` | `length / 2 - 1` |
| `A0` | 1.0 |
| `A4` | output bus `0xB45AE` (16') or `0xB45B2` (8') |

**Sums.** `level = 16 * taper * drawbar level`. Each item keeps one sum per wheel; the window word is `0x951F1 + wheel` (16') or `0x95241 + wheel - 12` (8'). `G` (`0xB44C9`, `0xB44CB`) is the soft clip of the item's total, written after the item. The generator word of the wheel (`0x9510A + wheel`) is `(0x7F00 - curve[n] b + 0x80) c` with `n` the held writes on the wheel, written for every partial, also at level zero. A key-down writes the generator word before the voice, a key-up after it.

**Drawbar move under held keys.** The update recomputes the sums at the new levels and writes 56 window words, `G`, 68 window words, `G`. No voice changes. The ARM does this some ticks after the edit; the stage does it at once.

## 4. Verification

```bash
uv run --with unicorn --with capstone python tools/arm_bass_alloc_oracle.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin keydown.snap --seeds 5 --events 150 --sixteen 3 --eight 6 --drawbars --golden
```

| Check | Result |
|---|---|
| Random key sequences, 220 events each, drawbars 5/0, 8/8, 8/8, 0/7, leakage routine off | every write and all 20 voice records equal after every event |
| The same, 150 events at drawbars 3/6 (the tool) | 14,169 writes equal |
| Three drawbar moves under three held keys | the 126 words equal, same order |
| Fixed script of 20 events (the tool's `--golden`) | 1,843 writes; the Rust port gives the same FNV-1a64 `0xba5ffefc290906fc` (`b3_bass_alloc_tests`) |
| `--leak --mode 1` and `2`: 80 and 60 event sequences with the leakage routine running | every write equal, its own included (8,563 and 6,387 writes at mode 1; 8,740 and 6,480 at mode 2); 6 drawbar edits under held keys, each rewrite equal (modes 1 and 2) |
| `--leak --mode 0`, seed 1, 80 events (Clean: the routine runs and writes nothing) | 7,642 writes equal |
| `--golden --leak --mode 1` and `2` (every event 300 ticks apart) | 2,522 and 2,754 writes; the Rust port gives the same FNV-1a64 `0x391321969f8fb178` and `0xa84e7350514ea5da` |
| These voice states through the native processor | equal to the compiled interpreter on the whole DM window after every one of 2,400 calls (`native/tests.rs`) |

The DSP side of this is the same machine as before; no `sharc-chain` audio run of the real key writes was made.

## 5. Tonewheel leakage (`0xC00BD9E0`)

Opt-in `--b3-bass-leak on` (`organ/b3_bass_leak.rs`), needs `--b3-bass-processor on`. It follows the global Tonewheel Mode of the Sound menu (not stored per program).

For each item (16', 8') the routine sums its window words through the leakage matrix and adds the sum to the window words:

```
leak[w] = sum_s M[s][w] * acc[s] >> shift        w = 24.. (the ARM global 0xC05415E4)
word[w] = acc[w] + leak[w]
```

| Tonewheel Mode | ARM mode field (object `+0x1C`) | `shift` | source wheels `s` of the item |
|---|---|---|---|
| Clean | 0 | no leakage | none |
| Vintage 1 (default) | 1 | 14 | `s >= w - 12` |
| Vintage 2 | 2 | 12 | all |

The oracle writes the mode field before each run. The booted harness held 1, and the shifts and sources of 1 and 2 are those of the B3 wheel law's Vintage 1 and 2.

`M` is at `bank0_CODE` `0x2B114C`: 103 source wheels by 79 destination wheels, bytes, `M[s][w - 24]`. Rows 24..102 are the matrix of the B3 wheel law ([organ-bleed-click](organ-bleed-click.md)); the Bass 16' item also reads rows 0..23. The port reads it from the user's file and finds it by content hash (v1.66; `+0x368` in v1.68, same bytes).

| Behaviour | Detail | Tag |
|---|---|---|
| Words sent | only those whose leak changed, also for wheels no key sounds | VERIFIED (run) |
| Key-down, key-up, drawbar rewrite | write `acc + leak` with the leak of the last run | VERIFIED (run) |
| Period | 240 ticks of 24 kHz (10 ms): the gaps between 22 distinct run ticks have the common divisor 240 (`period_report`, mode 1 and 2, seed 1, 80 events); no run while nothing changed | VERIFIED (run) |
| Phase of that period | runs at multiples of 240 of the stage's voice clock | ASSUMED |
| Tonewheel Mode change under held keys | runs at the next period | ASSUMED |

Size: on a two key sequence at drawbars 8/8 and Vintage 1 the stage output differs by -65 dB RMS from the output without it (a one-off probe). On one ARM key-down the largest leak was 183 units of `2^-23` against 111,200 for a partial. This explains the chord residue of [organ-bass-real-path](organ-bass-real-path.md).

Not ported: mode 3 of the routine (`>> 12` plus a second byte table), which none of the three Tonewheel Modes the crate models selects, and the Click Level curve the routine multiplies each word by (flat at Normal; High was not run on the Bass).

Factory bank v1.66: 4 of 384 programs sound a B3 Bass layer. The default audio of all 384 is unchanged; they change only with both switches on.

## 6. The stage

The Bass variant of the stage writes these words instead of the old record 0 words. The voice clock is `calls * 24000 / (43402.6 / 2)` and stands still while the stage idles (ASSUMED). The B3 model variant is unchanged.

At drawbars 8/8 the held state is quieter than the old record path by 0.2 to 1.5 dB RMS (keys 36, 48, 60 and the chord 36 43 48, DSP rate, a one-off probe). The level law is unchanged and carries no fitted gain.

## Implications

- The Bass now takes only the 16' and 8' drawbars, as the ARM does. The other seven and the percussion harmonic have no effect on it.
- Default audio is unchanged: the stage stays opt-in (D22, D41).

## Follow-ups

1. Mode 3 and Click Level High of the leakage routine (s5), if either is ever reachable.
2. Run the real key writes through `sharc-chain` and compare audio end to end.
3. A B3 Bass hardware clip and the default decision (owner).
