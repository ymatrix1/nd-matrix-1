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
| `sy_sample_loop::the_ring_runs_over_the_loop_end_without_a_cross_fade` failed: 7.1e-8 at the loop end, limit 1e-8 | the ring filter keeps its state over the jump | fixed in the test (branch `fix/sy-sample-tests`), 2026-12-26 |
| `sy_sample_flash::the_flash_route_...` failed: 23 voice words against 17 | both routes still send identical words; the count moved with the ARM0 frozen tick fix (f65928da, inferred by bisect) | count updated (branch `fix/sy-sample-tests`), 2026-12-26 |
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
- Re-run the lines in the second column of section 2 where they feed default audio.

## 6. The gate: what it proves

`tools/check_verified.py` runs in CI on every change. 2026-12-26 at `9cdbb32f`: 1952 tag blocks (comment blocks, so not the 1389 tag lines of section 1, and over all of `crates/`, not only `nord-core`), of which 1148 name no existing check and are listed in `tools/verified-baseline.txt`.

| Question | Answered by the gate |
|---|---|
| Does the tag name a test function or a `tools/` script that exists, or sit on a test? | Yes |
| Was a cited `tests::name` or `tools/` path renamed or deleted? | Yes |
| Does the check run in CI? Image-gated tests skip | No |
| Does the check pass? | No (the test suite does that, when the test runs) |
| Does the check compare the tagged value with firmware evidence, not with the port's own formula? | No |
| Is each of several `VERIFIED` claims in one comment block covered? | No: one check covers the block |

A tag can therefore pass the gate and be false. The gate stops a new tag with no check at all and a check that disappears.

Not counted as a check: a research note, a `.rs` file name without a test name, a `cargo` or `ns4` command, a script name without `tools/`. Most baseline lines cite one of the first two.

## 7. Baseline entries outside `nord-core` and `nord-sharc` (2026-12-27)

184 baseline lines in `nord-arm`, `nord-lle`, `nord-gui`, `nord-manager`, `nord-panel`, `nord-plugin` and `nord-tools`, run with the v1.66 images and factory bank. Tests and wording for `nord-lle` and `nord-arm` build on PRs 1734 and 1755.

| Outcome | Lines |
|---|---|
| Names an existing check | 71 |
| Names a new or strengthened test | 72 |
| Retagged `EMPIRICAL` or `ASSUMED` | 38 |
| Comment only pointed at another tag or was a legend (reworded) | 3 |
| Tagged value wrong | 0 |

False statements next to correct values, now corrected: the DAC clip code address (`lle/block.rs`), the FX unit post size for types 6 to 9 (`fx_install_at.rs`, [lle-fx-stage-install](lle-fx-stage-install.md)), the SMP read example (`flash_service.rs`, [ffs-mount](ffs-mount.md)) and the Output menu title range (`nord-panel`).

The gate does not scan `tools/`. [verified-mentions-tools.csv](data/verified-mentions-tools.csv) lists the files there that mention `VERIFIED` (a text search, so it includes prose and the gate's own code); none of them were audited here.

Limits:

- The image tests return early without local images, so CI does not run their comparisons.
- Mutation checks were not repeated for every line; some ported tests rest on the mutation column of PR 1734.
- A retag to `EMPIRICAL` or `ASSUMED` means no check was found here, not that the value is wrong.
