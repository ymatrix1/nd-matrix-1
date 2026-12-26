# Adversarial audit of the VERIFIED tags

- **Checked:** 2026-12-26
- **Sources:** `crates/nord-core/src` at `4a39194d`; OS v1.66 update file (ARM and SHARC images unpacked locally), OS v1.68 update file for the v1.68 claims, factory bank RevK v1.66. None of them is committed (D128).
- **Question:** how do we know the VERIFIED tags are right? For each: is there a named check, does it run and pass, and does it compare against firmware or LLE evidence instead of the port's own formula?

## 1. Result (tag lines)

| Scope | Checked | Held | Retagged or split | Wrong value | Claim fails, not edited | Not checkable |
|---|---|---|---|---|---|---|
| engine, cbin, other | 185 | 166 | 19 | 0 | 0 | 0 |
| fx | 376 | 371 | 4 | 0 | 1 | 0 |
| synth | 342 | 335 | 7 | 0 | 0 | 0 |
| piano, sinc | 170 | 167 | 3 | 0 | 0 | 0 |
| organ | 316 | 314 | 1 | 1 | 0 | 0 |
| **Total** | **1389** | **1353** | **34** | **1** | **1** | **0** |

"Held" includes tags whose wording or cited test name was corrected.

## 2. How deep "held" goes

Not every held line was re-derived. The split is an estimate made per block or per file.

| Scope | Re-run against image, LLE, oracle or ARM capture | Tests on committed data, or read only |
|---|---|---|
| engine | about 112 | about 54 |
| fx | about 309 | about 62 |
| synth | about 160 | about 175 |
| piano | about 132 | about 35 |
| organ | about 270 | about 44 |

About 980 of 1389 lines have re-run firmware evidence. About 370 rest on a passing test against committed CSV or golden data, a research note, or a reading of the code.

## 3. The one wrong value

`organ/vox_output.rs` `SECTIONS` (default Vox path) was a 4 digit copy of the image words `DM 0xE2CC4..`, `0xE2CE4..`, `0xE2D04..` of PNO core 1, off by up to 1.4e-4 (about 0.003 dB). Fixed in its own change.

## 4. Open findings

| Finding | Evidence | State |
|---|---|---|
| `fx/amp_eq.rs` "Direction VERIFIED by the vendor manual" should be EMPIRICAL | provenance rule: a manual is not firmware evidence | retagged EMPIRICAL, 2026-12-26 |
| `sy_sample_loop::the_ring_runs_over_the_loop_end_without_a_cross_fade` fails: frame 21992 differs by 7.1e-8, limit 1e-8. It backs a VERIFIED line in `specs/synth-engine.md` | run with v1.66 images on `4a39194d` | cause not determined |
| `sy_sample_flash::the_flash_route_sends_the_sy_the_same_voice_words_as_the_library_stand_in` fails: 23 voice words against 17 | same run | cause not determined; the local `eeprom-sample.bin` was built here and may differ from the author's |
| White noise seeds 3 and 4 are used on every core; ORG core 1 holds 1 and 2, PNO core 2 holds 5 and 6 | image words, ARM voice pool run | default path, changes only the noise sequence |
| `npno_level/fw_facts.rs` claims ten factory files; two were run | `--npno` takes one file | not edited |
| `nord-sharc` `sharc_ref/two_frames.rs` passes without checking when `SY/core1_sram.bin` is missing | read and run | not edited |
| Spec mirrors of the retags in `midi-and-control.md`, `synth-engine.md`, `effects-and-routing.md` | `organ-engine.md` states none of the retagged claims | done 2026-12-26 |

## 5. Gap: CI runs none of the image-gated checks

A test that needs a firmware image returns early and passes. With the images present, two real problems showed that CI cannot see: two `fw_super2` goldens failed when `NS4_WAVE_TABLES` was set (table leak between tests), and the two SY tests above fail.

Local inputs needed for the SY tests: `SY/core1_sram.bin` and `SMP/core1_sram.bin` from `tools/ns4_dsp_raw.py` (not `ns4_dsp_ldr.py`), `arm/sample.nsmp4` (`Carina Accordion 1_PS 4.1`) and `arm/eeprom-sample.bin` (`arm_screens.py boot`, `arm_store.py store`, `make_program_eeprom.py` with "Acoustic Guitar").

## Implications

- No audible error was found in the values behind VERIFIED tags. That is a statement about the firmware and the checks above, not about a hardware instrument.
- Most retags are manual or video claims, fitted values, and checks that compared the port with itself.

## Follow-ups

- A scheduled or manual job on the owner's machine that runs the suite with every image variable set and fails on any `SKIPPED` line.
- Resolve the two SY test failures.
- Re-run the lines in the second column of section 2 where they feed default audio.
