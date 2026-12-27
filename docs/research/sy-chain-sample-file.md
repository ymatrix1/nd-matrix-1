# The SY reads a sample through its own chain from the file as laid out on flash

- **Checked:** 2026-12-26, OS v1.66, release build.
- **Sources (local, never committed):** OS v1.66 images, the factory library sample `Carina Accordion 1_PS 4.1.nsmp4`, the factory program `Acoustic Guitar` as the stored program, `lle_engine_run`.
- **Question:** bean `ns4-lla7`: can the SY's external-port chain deliver a sample from the user's bank for any note, instead of the decoded PCM feed and the staging fill?

Tags follow `.agents/rules/provenance-in-code.md`. Addresses, counts and derived values only.

## 1. The address the ARM names is a word of the laid out file

Flash content as `ffs_image` lays a file out: a 12 byte head (length and two zero words), then the sample device file (`sample_bind::sample_device_image`). Words are big endian.

| Check | Result | Status |
|---|---|---|
| First packed block of a stroke against its data start word (`\0stk` header `+0x12`) | 32 words behind it, all 47 strokes | EMPIRICAL (one file, throwaway script) |
| The golden note (key 60): ARM address page 12 position `0x2C60` (`12 * 0x3FE0 + 0x2C60 = 0x32AE0`) plus read offset 7 | `0x32AE7`, the first block of stroke 11 (start word `0x32AC7`) | EMPIRICAL (same file) |

So the chain needs no placement per note: the whole file loaded at logical word 0 (`sample_pcm::flash_words`) is enough.

## 2. `lle_engine_run --sy-chain`

`--sample FILE --sy-chain` loads those words as the SY's flash. The PCM feed and the staging fill (`STAGING_FILL`) are both off, so the SY's own unpacker, tail filter and loops run. Opt-in; without it the run is unchanged.

Firmware routing, effects off, velocity 100, note on at tick 1,500, off at 12,000, 16,000 ticks. Host output, PCM feed against chain:

| Note | Difference | Status |
|---|---|---|
| 60 | at most `9.5e-7` over the whole run (peak 0.048) | EMPIRICAL |
| 48 | at most `8.5e-7` up to frame 26,037, then up to `4.9e-3` in the release | EMPIRICAL |
| 72 | at most `8.5e-7` up to frame 14,465. From frame 15,790 the PCM feed falls to about a tenth of the level and the chain keeps sounding | EMPIRICAL |

The PCM feed plays zeros past the stroke data (`pcm_feed.rs`) and has no loop, so the late differences are the expected ones. That they are loops is ASSUMED: the loop points were not decoded and compared.

## Limits

- One sample file. A second file (`--sample-layer`) is refused: where the ARM would place it in one flash address space is not modelled.
- The ARM still has no storage model: the bind is the stand-in of `BindAtArm`, so which sample a program asks for is not the firmware's choice.
- The golden `sy-key` scenario is unchanged.
- Not compared with the native sample engine or a recording (OQ104).

## Implications

- `--sy-chain` keeps sounding past the end of a stroke, where the PCM feed plays zeros. Whether what it plays there is the right loop is not shown (s2), so it is not yet a reference for loop or release checks.

## Follow-ups

- Serve the whole `.ns4b` library (`library_flash`) to the SY chain, so several layers can play their own files.
- Compare the chain's frame words with the native sample engine (`ns4-lla7`, criterion 2).
