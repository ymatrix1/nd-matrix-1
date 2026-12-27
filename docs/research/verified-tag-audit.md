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
| `npno_level/fw_facts.rs` claims ten factory files; two were run | `--npno` takes one file | run on 15 files, holds (section 8.3) |
| `nord-sharc` `sharc_ref/two_frames.rs` passes without checking when `SY/core1_sram.bin` is missing | read and run | not edited |
| Spec mirrors of the retags in `midi-and-control.md`, `synth-engine.md`, `effects-and-routing.md` | `organ-engine.md` states none of the retagged claims | done 2026-12-26 |

## 5. Gap: CI runs none of the image-gated checks

A test that needs a firmware image returns early and passes. With the images present, two real problems showed that CI cannot see: two `fw_super2` goldens failed when `NS4_WAVE_TABLES` was set (table leak between tests), and the two SY tests above fail.

2026-12-26: every such return now goes through `nord_testskip::skip` (Python `tools/testskip.py`), which prints `SKIPPED: <test> (<file>:<line>): <reason>`. `tools/run_gated_tests.py` lists them; `NS4_REQUIRE_IMAGES=1` (its default) fails them. Without any firmware or bank data, **511 tests** (490 Rust, 21 Python) have at least one check that does not run, which is what CI sees. Not counted: 20 Python tests skipped for a missing package, tool or opt-in; ARM JIT tests on a host without native code; a gate that does not use the helper (found by a probe of env and path lookups per test on 2026-12-26, so a later one can slip in; a test forbids ad hoc skip prints, not silent returns).

Local inputs needed for the SY tests: `SY/core1_sram.bin` and `SMP/core1_sram.bin` from `tools/ns4_dsp_raw.py` (not `ns4_dsp_ldr.py`), `arm/sample.nsmp4` (`Carina Accordion 1_PS 4.1`) and `arm/eeprom-sample.bin` (`arm_screens.py boot`, `arm_store.py store`, `make_program_eeprom.py` with "Acoustic Guitar").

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

## 8. Second pass: every image variable set (2026-12-26)

Base `3332c278`. Local images: OS v1.66 and v1.68 ARM and SHARC images, the factory bank, its 38 `.npno` files, per-program EEPROMs, the ARM boot log, per-core message scripts, the PRU0 program.

### 8.1 Suite

| Run | Result |
|---|---|
| `cargo test --workspace --all-targets --all-features`, images set | 9,685 passed, 4 failed, 10 ignored |
| The 4 failures, rerun with the right setup | all pass |
| `uv run pytest`, images set | 5,199 passed, 1 failed, 15 skipped |
| Ignored `diff_real_org_*` with `NORD_SHARC_ORG_IMAGE` | 2 passed |

| Failure | Cause | Kind |
|---|---|---|
| `lle_engine_run` `with_the_link_...` | `arm/eeprom.bin` must hold a program with a sample layer | setup |
| `lle_engine_run` `a_layer_an_octave_down_...` | `NS4_LLE_FLASH_IMAGE` set for every test: the ARM boot ran out of budget | setup |
| `nord-lle` `smp_gate_job` | `arm/eeprom.bin` must hold a piano program | setup |
| `nord-plugin` `lle_bridge` golden hash | `NS4_WAVE_TABLES` changes the render the hash was taken without | setup |
| `test_arm_bulk_tables` v1.66 against v1.68 boot | `arm_layout.translate_value` could not rebuild a named tuple | bug, fixed (PR 1740) |

One environment cannot serve every test: `fx_effect` and `fx_pump_self_start` want "B3 Old Forest" in `arm/eeprom.bin`, the two rows above want other programs.

| Skipped, or passing without checking | Why |
|---|---|
| 8 `nord-sharc` benchmarks (`#[ignore]`) | benchmarks, not checks |
| `nord-arm` native-tier difftests (they assert the fallback) | `NATIVE_TARGET_PROVEN` is Windows x86_64 only |
| `libdsp_cycles_measured` simulator columns | no `.reference/libdsp_cycles_fixture.txt`, needs CCES |
| `piano/sfz_bank` real-bank test | `NS4_SALAMANDER_SFZ`, a third-party library, not fetched |
| `nord-gui` `library` factory test | opens a path relative to the crate directory and ignores `NS4_FACTORY_BACKUP`: it never checks under `cargo test`. Found by tracing failed opens with `strace` |
| `nord-lle` golden pin test, until a pin is written | the pin is a recording of our own output, so it proves nothing about the firmware |
| pytest, 6 | CCES is not installed |
| pytest, 9 | `torch`, `peft`, `transkun` are not installed (model training) |

### 8.2 Default audio tags that rested on committed data or reading (section 2)

The numeric tables and constant blocks under VERIFIED doc comments were re-read against the images or re-run on the ARM. Behaviour claims, inline literals and function-level tags were **not** re-checked, so section 2's second column is only partly closed.

| Finding | State |
|---|---|
| 8 constants were decimal or 1 ulp copies of a firmware word (compressor slow attack and release, 4/3 twice, super saw band clip, mix keep factor, Vox gain, percussion dry gain) | fixed with a check each (PR 1764; the compressor pair reached `main` first) |
| `organ/percussion_fw_env.rs` fast and soft level words: only a research note; a quick ARM capture did not reproduce them | open |
| `piano/timbre_filter` `CLAV_MODES`, `fx/fw_pe_ops.rs` `RECIPS_SEED`, `synth/fw_glide.rs` `RATE_AT_KNOB_64` | open: no independent check |
| `fx` `AMP_FW_WORDS`, `RM_RATE_128`, `organ/vox_keys.rs` `DRAWBAR_SLOTS`: values hold, tests are partial | open |

### 8.3 VERIFIED lines added or changed since `4a39194d` (175 lines, `vendor/` skipped)

About 150 hold (about 110 re-checked, about 40 read). About 17 need `sharc-ref`, `sharc-chain`, `sharc-run` or a long `lle_engine_run` and were not checked. The rest, fixed in PR 1755:

| Finding | Change |
|---|---|
| `lle/block.rs` DAC clip cited `0x1C6E40` (all zero); it is at `0x121321` | address fixed, image-gated test |
| `cbin/program_switches.rs` cited only the `presets.rs` test | cites the LLE patch run |
| `LEAVE_RELEASE_STATES` cited a test that never read it | the test drives it into the image |
| Extern Bank Select Off and CC number compared the port with itself | ASSUMED; channels now tested against the parameter table |
| `tools/arm_native_event_diff.py` random direction cited a port constant | EMPIRICAL |
| Wrong tool name, wrong section number, a port file cited for the Farfisa key range | citations fixed |
| Black Upright key-up at velocity 90 depends on run order | recorded; 8 of 8 velocities reproduced |

`npno_level/key_up.rs` and section 4's `fw_facts.rs` row: `tools/arm_piano_resonance_voices.py` now ran on all 15 factory grands and uprights. 13 have file byte `0x54B` set and match on 16 of 16 scenarios each; 2 (Bright Grand, EGrand 3) have it clear and the ARM requests no voice. The "ten files" claim holds.

### 8.4 `nord-sharc` not-checked rows (`data/verified-recheck-sharc.csv`)

#1737 retagged all 118 to EMPIRICAL or ASSUMED while this pass ran, so none of them is a false VERIFIED now. PR 1750 adds image checks for 8 rows (DMA channel 0, IIR and FIR accelerator addresses, FIR DMA view tag, bus tap scale) and restores VERIFIED for the address or value only.

A one-off read in this pass against public ADI documents and the images agreed with about 45 more of the rows. It is not a check, so their tags stay as #1737 left them. It is a lead for later work: the ADSP-214xx HRM and programming reference are public and hold the IIR, DMA channel, SPI and SRU register tables.

## Implications

- No audible error was found in the values behind VERIFIED tags. That is a statement about the firmware and the checks above, not about a hardware instrument.
- Most retags are manual or video claims, fitted values, and checks that compared the port with itself.

## Follow-ups

- A scheduled or manual job on the owner's machine that runs the suite with every image variable set and fails on any `SKIPPED` line.
- Re-run the lines in the second column of section 2 where they feed default audio.
