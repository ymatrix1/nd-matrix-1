# Organ VERIFIED tags: which check backs each one

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 and v1.68 update files; `bank0_CODE` / `bank0_SRAM` of v1.66; the PNO core 1 SRAM image (`tools/ns4_dsp_images.py`, `tools/ns4_dsp_ldr.py`).
- **Question:** does every `VERIFIED` tag under `crates/nord-core/src/organ` name a check that compares the value with firmware evidence?

## After the `main` merges of 2026-12-27

Other re-check pull requests merged while this one was open and settled many of the same tags. Where `main` had already fixed a tag, its text was kept. The tables below record the runs as made before those merges, so a count or a tag here can differ from the source.

## Tool runs (all passed, OS v1.66)

| Command | Result |
|---|---|
| `cargo test --release -p nord-core --lib organ::` with `NS4_WAVE_TABLES`, `NS4_OS_UPDATE_166`, `NS4_OS_UPDATE_168` | 640 tests, no image-gated skip |
| `tools/arm_b3_alloc_oracle.py --golden` (percussion off, second, third) | 1,537 / 1,794 / 1,794 writes, FNVs equal the Rust golden |
| `tools/arm_b3_alloc_oracle.py` random run (percussion off, seed 1 only) | 10,351 writes equal |
| `tools/arm_bass_alloc_oracle.py --drawbars --seeds 1` | 20,948 writes and 6 drawbar rewrites equal |
| `tools/arm_b3_wheel_law.py verify`, `keydown` | 0 differing words |
| `tools/arm_organ_perc.py` | 6 settings; the `0xB44B6..0xB44EB` words equal the constants |
| `tools/arm_organ_weights.py verify` | all notes match |
| `tools/arm_zone_capture.py organ --models 0 3`, `1 2` | note 60 words identical at velocity 1, 32, 64, 100, 127 |
| `tools/arm_vox_flags.py verify`, `arm_vox_slots.py` | match |
| `tools/arm_vox_queue.py verify` | 127 of 127 combinations match |
| `tools/arm_model_paths.py` | routine slots of models 0..5 |
| `tools/arm_tick_probe.py all` | 24,000 Hz, rotor entry period 240, 17 periodic entries |
| `tools/arm_leslie_speeds.py`, `arm_leslie_settings.py`, `arm_rotor_stop.py`, `arm_layer_level.py`, `organ_b3_scanner.py arm` | equal |
| `tools/organ_oracle_audio.py verify`, `organ_post_oracle.py verify`, `organ_bank_ref.py compare`, `organ_farfisa_oracle.py tables` | bit exact or within the printed error |

## Mutation run

45 constants were each changed by a small amount and the organ tests rerun with the OS files. A cited test that stays green does not check the value.

| Result | Constants |
|---|---|
| Caught by an existing test | 39 (citations moved to a test that fails) |
| Survived, now caught by a new test | `PERC_DELAY`, both `CLIPPED` words, `MIN_KEY`, `DEFAULT_SLOTS`, `GAIN_STEP` |

Not mutated: tags backed only by a tool run, a fingerprint or a whole-table comparison.

## Downgraded

| Item | Now | Reason |
|---|---|---|
| `b3_bass_state` key-up, the `G` resync (19 %) | EMPIRICAL | one run, no committed check (the window words stay VERIFIED) |
| `farfisa_fw` weight offset `+0x135` value | EMPIRICAL | one LLE run; the ARM key-down capture holds three offsets |
| `rotor_arm::LIST_ENTRIES` = 21 | EMPIRICAL | one LLE memory peek; the Python harness lists 17 |
| `vibrato_link::level_for_scanner`, `scanner::pipe_bank_vibrato` | ASSUMED | the argument was read from a listing; only the call sites repeat |

## Decimal copies

No organ line is left in the baseline. Three constants are decimal copies of a firmware word and are tagged with a stated tolerance.

| Constant | Word | Distance |
|---|---|---|
| `PERC_ON_DRY_GAIN` 0.7 | `0x3F333332` (ARM edit capture) | 1 ulp |
| `vibrato_bank::SMOOTH_KEEP` 0.99 | `0x3F7D70A3` (PNO image) | 1 ulp |
| `vox_source::OUTPUT_LEVEL` 0.61989 | `0x3F1EB100` (boot capture) | 1.7e-6 |

PR 1764 replaces these with the exact words.

## Not covered

- Image-gated tests and the ARM tools do not run in CI.

## Implications

A named check is not a CI guarantee. Most organ evidence needs the user's OS update file.

## Follow-ups

- A committed check for the LLE list length and the `+0x135` write.
- A repeatable ARM check of the vibrato enable argument.
