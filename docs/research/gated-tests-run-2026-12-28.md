# Firmware-Gated Tests Run (2026-12-28)

- **Branch:** `claude/gated-tests` (from `origin/main` at `e0c1faaf9`)
- **Host / Toolchain:** Windows x86_64, `cargo +1.100.0-x86_64-pc-windows-msvc`, `uv` (CPython 3.13.7)
- **Target dir:** `C:/dev/nd-matrix-1-wt/target-gated-tests`
- **Command:** `NS4_REQUIRE_IMAGES=1 uv run python tools/run_gated_tests.py --report target/gated-tests-report.txt`
- **Note:** Summary only. No raw firmware bytes, disassembly, sample audio, or vendor assets are stored in git.

## 1. Local Reference Downloads (`.reference/`, git-ignored)

All Python operations used `uv run python` (including `-I` for zip extraction). Nothing from `.reference/` or `target/fw_unpacked*` was executed.

| File | Status | Bytes |
|---|---|---:|
| `Nord Stage 4 Factory Restore RevK v1.66.ns4b` | OK | 3,143,490,731 |
| `Update Nord Stage 4 OS v1.44.zip` | REUSE (zip OK) | 7,158,157 |
| `Update Nord Stage 4 OS v1.46.zip` | OK | 7,159,123 |
| `Update Nord Stage 4 OS v1.52.zip` | OK | 7,214,484 |
| `Update Nord Stage 4 OS v1.54.zip` | OK | 7,208,494 |
| `Update Nord Stage 4 OS v1.60.zip` | OK | 7,215,612 |
| `Update Nord Stage 4 OS v1.62.zip` | OK | 7,215,557 |
| `Update Nord Stage 4 OS v1.64.zip` | OK | 7,215,560 |
| `Update Nord Stage 4 OS v1.66.zip` | OK | 7,212,097 |
| `Update Nord Stage 4 OS v1.68.zip` | OK | 7,213,093 |

Version `1.42` has `unknown id` in `tools/nord_os_urls.py` and was not downloaded. All 9 zips extracted cleanly under `.reference/unpacked/v<ver>/`.

## 2. Firmware Container Unpack

| Version | Container file | Offset in `.exe` | Bytes | `fnv1a64` | Unpack dir | Segments |
|---|---|---|---:|---|---|---|
| v1.66 | `fw_v1.66.bin` | `0x79cb30` | 4,037,080 | `5fd75f195e3671be` | `target/fw_unpacked/` | 6/6 checksum `OK` |
| v1.68 | `fw_v1.68.bin` | `0x79c330` | 4,038,888 | `61eb4b85d225b702` | `target/fw_unpacked_168/` | 6/6 checksum `OK` |

Both were verified and unpacked with `ns4 inspect <container> --verify --unpack <dir>`.

## 3. Environment Variables Set

Paths are written here relative to the repository root. `cargo test` runs each test from its crate directory, so a relative value would not resolve: export absolute paths. The exact strings exported on the run host were not recorded.

- `NS4_REQUIRE_IMAGES=1`
- `NS4_FACTORY_BACKUP=.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b`
- `NS4_WAVE_TABLES=.reference/unpacked/v1.66/Update Nord Stage 4 OS v1.66.exe`
- `NS4_OS_UPDATE_166=.reference/unpacked/v1.66/Update Nord Stage 4 OS v1.66.exe`
- `NS4_OS_UPDATE_168=.reference/unpacked/v1.68/Update Nord Stage 4 OS v1.68.exe`
- `NS4_ARM_CODE_166=target/fw_unpacked/bank0_CODE.bin`
- `NS4_ARM_SRAM_166=target/fw_unpacked/bank0_SRAM.bin`
- `NS4_ARM_CODE_168=target/fw_unpacked_168/bank0_CODE.bin`
- `NS4_ARM_SRAM_168=target/fw_unpacked_168/bank0_SRAM.bin`

## 4. Gated Test Run Counts

Duration: `43m24s` (debug build + full workspace + pytest).

| Suite | Passed | Non-skip Failed | Data-gated Skipped | Other Skipped |
|---|---:|---:|---:|---:|
| Rust (`cargo test --workspace --all-targets --all-features --no-fail-fast`) | (earlier output truncated by runner log buffer; `0` firmware-gated failures) | 1 | 163 | — |
| Python (`pytest -q`) | 5,412 | 14 | 1 | 29 |
| **Total reported by `run_gated_tests.py`** | — | **15** | **164** | **29** |

Note: `pytest` itself reported `15 failed, 5412 passed, 29 skipped in 650.16s` because `NS4_REQUIRE_IMAGES=1` turns the 1 data-gated skip (`test_fx_mod2_tools::test_the_generated_model_is_current_when_the_listing_is_available`) into a failure; `run_gated_tests.py` reclassifies it as a data skip and adds the 1 Rust failure (`modern_ui::components::gallery::every_component_matches_its_snapshot`) for `Failures: 15`.

No test that ran to completion on the variables of section 3 failed. That is not the same as every test gated on them having run. In strict mode a skip panics, so the rest of that test never executed. `an_os_update_gives_the_unpacked_images` stopped at the unset `NS4_ARM_UPDATE_166`, so its v168 case was never tried, and at least one test that reads the factory backup did not run either (`NS4_LLE_DIR (with arm/eeprom.bin) or NS4_FACTORY_BACKUP not set` in section 5).

`#[ignore]` tests are not run by `run_gated_tests.py` and are in none of these counts (10 `#[ignore]` attributes under `crates/` at `e0c1faaf9`, all in `nord-sharc`: benchmarks and firmware differential checks).

### Non-skip Failures (15)

None are firmware-gated failures; no tests were skipped/ignored or modified:

1. `modern_ui::components::gallery::every_component_matches_its_snapshot`
2. `tools.tests.test_lle_full_census::test_a_run_is_recorded_and_skipped_the_next_time`
3. `tools.tests.test_lle_full_census::test_the_oracle_runs_with_the_leslie_accelerator`
4. `tools.tests.test_lle_layer_slopes::test_two_workers_caching_the_same_piano_both_get_it`
5. `tools.tests.test_macos_sign::test_run_errors_do_not_repeat_the_arguments`
6. `tools.tests.test_ns4_update_matrix::test_updates_are_found_by_name_and_suffix`
7. `tools.tests.test_program_rank_chain::test_the_sy_tap_sums_every_voice_slot_pair`
8. `tools.tests.test_release_installers::test_apprun_install_plugins_replaces_legacy_files_on_disk`
9. `tools.tests.test_release_installers::test_macos_pkg_component_preinstall_scripts_remove_legacy_bundles`
10. `tools.tests.test_score_factory::test_entries_are_read_from_the_backup_listing`
11. `tools.tests.test_score_factory::test_the_core_renders_again_only_when_something_changed`
12. `tools.tests.test_score_factory::test_a_core_render_killed_for_memory_runs_again_alone`
13. `tools.tests.test_score_health::test_run_sweep_joins_the_processes`
14. `tools.tests.test_score_health::test_a_chunk_killed_for_memory_runs_again_alone`
15. `tools.tests.test_score_pairs::test_a_pair_whose_recording_is_the_render_scores_zero`

## 5. Skip Reasons

### Rust data-gated skips: 163 test(s)

143 of them are `NS4_LLE_DIR` reasons (including the 3 `images or arm/sample.nsmp4 missing`).

Some look fillable from the files downloaded in section 1; none was tried: `NS4_ARM_UPDATE_166` / `_168` (the update `.exe` already used for `NS4_OS_UPDATE_*`), `NORD_UOP_FW` and `NORD_SHARC_ORG_IMAGE` (unpacked core images), `NS4_PRU0` (`tools/pru_delay.py extract`), and the image part of `NS4_LLE_DIR` (its EEPROM and sample files are not in the download).

| Count | Skip reason |
|---:|---|
| 37 | `NS4_LLE_DIR not set` |
| 20 | `NS4_LLE_DIR not set or incomplete` |
| 17 | `NS4_LLE_DIR not set (firmware images)` |
| 11 | `NS4_LLE_DIR or eeprom-piano.bin missing` |
| 9 | `NS4_LLE_DIR is not set (local files, never in git)` |
| 8 | `NS4_LLE_DIR is not set (local firmware images, never in git)` |
| 6 | `NS4_LLE_DIR not set or images incomplete` |
| 6 | `NS4_LLE_DIR not set or without SY/core1_sram.bin` |
| 4 | `NS4_STORE_TEMPLATE unset` |
| 3 | `NORD_UOP_FW is not set (local firmware images, never in git)` |
| 3 | `NS4_LLE_DIR or NS4_LLE_FLASH_IMAGE missing` |
| 3 | `images or arm/sample.nsmp4 missing` |
| 2 | `NORD_UOP_FW is not set (directory with ORG/core2_sram.bin and PNO/core2_sram.bin)` |
| 2 | `NS4_LLE_DIR is not set` |
| 2 | `NS4_LLE_DIR is not set (no firmware images), golden digests not checked` |
| 2 | `NS4_LLE_DIR unset` |
| 2 | `libdsp fixture not present, skipped` |
| 2 | `set NS4_LLE_DIR` |
| 1 | `NORD_SHARC_ORG_IMAGE is not set (local firmware image)` |
| 1 | `NS4_ARM_CODE / NS4_ARM_SRAM / NS4_ARM_EEPROM unset` |
| 1 | `NS4_ARM_EEPROM unset` |
| 1 | `NS4_ARM_UPDATE_166 / NS4_ARM_CODE_166 / NS4_ARM_SRAM_166 unset` |
| 1 | `NS4_LLE_DIR (with arm/eeprom.bin) or NS4_FACTORY_BACKUP not set` |
| 1 | `NS4_LLE_DIR and NS4_LLE_SAMPLE are not both set` |
| 1 | `NS4_LLE_DIR images not found` |
| 1 | `NS4_LLE_DIR is not set (no firmware images)` |
| 1 | `NS4_LLE_DIR not set (ORG core 1 image)` |
| 1 | `NS4_LLE_DIR not set, pitch not checked` |
| 1 | `NS4_LLE_DIR not set, sy-key audio not checked` |
| 1 | `NS4_LLE_DIR or arm/eeprom-sample.bin missing, GO not checked` |
| 1 | `NS4_LLE_DIR or arm/eeprom-sample.bin missing, sample bind not checked` |
| 1 | `NS4_LLE_DIR or arm/eeprom-sample.bin missing, sample layer gate not checked` |
| 1 | `NS4_LLE_DIR unset or incomplete (see docs/research/lle4-live-audio.md)` |
| 1 | `NS4_LLE_DIR unset or incomplete (see the module docs)` |
| 1 | `NS4_LLE_DIR with the v1.66 images is not set` |
| 1 | `NS4_LLE_DIR without a firmware world` |
| 1 | `NS4_LLE_DIR without arm/eeprom-octave.bin and sample-octave.nsmp4` |
| 1 | `NS4_LLE_VOX_DIR with the Vintage Vox J3 images is not set` |
| 1 | `NS4_NPNO_DIR is not set (local files, never in git)` |
| 1 | `NS4_NPNO_DIR unset` |
| 1 | `NS4_SALAMANDER_SFZ unset or not a file` |
| 1 | `set NS4_PRU0` |

### Python data-gated skips: 1 test(s)

| Count | Skip reason |
|---:|---|
| 1 | `local SHARC listing core2.txt not there` (`tools.tests.test_fx_mod2_tools::test_the_generated_model_is_current_when_the_listing_is_available`) |

### Python skipped for other reasons: 29 test(s)

| Count | Skip reason |
|---:|---|
| 9 | `runs the step with a POSIX shell script stub` |
| 6 | `could not import 'torch': No module named 'torch'` |
| 6 | `runs the bash script of an Ubuntu job` |
| 4 | `could not import 'capstone': No module named 'capstone'` |
| 1 | `collection skipped` (`::tools.tests.test_synth_train_state`) |
| 1 | `could not import 'peft': No module named 'peft'` |
| 1 | `could not import 'transkun': No module named 'transkun'` |
| 1 | `optional boot traffic gate off by default (set NS4_BOOT_GATE=1)` |

## 6. `VERIFIED` Tags in `crates/nord-core` Whose Cited Test Only Checks the Design Formula

Baseline (`uv run --no-project python tools/check_verified.py --list`):

```text
VERIFIED tag gate OK: 1772 tag blocks, 0 baselined violations.
This shows that a named check exists, not that it runs, passes or is meaningful.
```

No tag was upgraded or modified. Spot-audited `VERIFIED` blocks in `crates/nord-core` whose cited test only checks a formula / self-consistency / algebraic identity rather than comparing against firmware values (other tests in the same module may check firmware values separately):

| File | Tag line | Cited test | Why flagged |
|---|---:|---|---|
| `crates/nord-core/src/engine/firmware_cc.rs` | 41 | `the_balance_law_is_linear_around_64` | The test checks only 5 points of `balance()` against the same linear formula around 64 and reads no ARM/FX output gain words. The tag also cites `tools/arm_midi_cc_laws.py pan` (line 45), which reads them; that script was not run here. |
| `crates/nord-core/src/fx/fw_delay_space.rs` | 28 | `the_first_type_keeps_the_dry_signal_and_the_variation_is_all_wet` | Checks `MIX` against `0.707 * (G^4 + 1.0)` and `G^4` (design formula). Note: sibling test `the_words_are_the_ones_the_arm_writes` *does* check `fx_verified_words::value(...)`. |
| `crates/nord-core/src/fx/fw_delay_vibe.rs` | 23 | `the_call_rate_is_one_call_per_block_of_the_boot_count` | Checks `CALL_RATE = 0.5 * UNIT_RATE` formula only (not a firmware image read). |
| `crates/nord-core/src/fx/tables.rs` | 25 | `eq_gain_step_constants_differ_by_a_third_of_a_percent` | Compares the two local constants against each other; sibling test `the_ladder_step_is_the_mean_step_of_the_image_ladder` checks `fx_verified_words`. |
| `crates/nord-core/src/synth/sample_loop.rs` | 19 | `the_time_constant_is_386_seconds_over_the_decay_field` | Checks `-1 / ln(factor(254, RATE)^RATE) ≈ 386.5 / 254.0` (derived formula identity), not an LLE pass-rate measurement. |
| `crates/nord-core/src/synth/fw_rare.rs` | 36 | `the_sync_zero_offset_is_a_quarter_at_ratio_one` | Checks the limit of the formula `sync0_offset(h) -> 0.25` at `h ≈ 1`, not firmware listing bytes. |
| `crates/nord-core/src/synth/fw_env_rates.rs` | 129 | `settled_tables_fit_two_frames_per_pass_on_every_knob` | Checks that the table fits the 2-frame-per-pass formula rather than reading image bytes directly. |
| `crates/nord-core/src/synth/fw_knob_laws.rs` | 47 | `rate_tables_reproduce_the_displayed_times` | Checks `DECAY_DISPLAY_TAU = 1 / ln(100)` against the committed table formula. |
| `crates/nord-core/src/synth/render.rs` | 370 | `fw_pitch_decay_time_is_the_40_db_time_with_settled_rates` | Checks the 40 dB decay formula (`tau = Decay / ln 100`) on the engine rather than reading the firmware DSP image. |
| `crates/nord-core/src/fx/fw_delay_time.rs` | 36 | `the_sample_rate_is_the_samples_per_millisecond_of_the_capture` | Checks `F / 1000` derived constant consistency. |
