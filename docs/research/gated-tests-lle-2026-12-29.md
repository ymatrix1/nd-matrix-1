# Firmware gated tests with the LLE image directory

- **Checked:** 2026-12-29, Linux x86_64 cloud VM, `main` at `55538a84` plus the Python fixes of this branch.
- **Sources (local, never committed):** factory bank v1.66, OS updates v1.66 and v1.68, images unpacked from them.
- **Question:** what do the tests that need `NS4_LLE_DIR` say? Follows the Windows run of pull request 1990, which left 163 Rust tests skipped.
- **Command:** `uv run python tools/run_gated_tests.py --allow-skips` with `CARGO_PROFILE_DEV_OPT_LEVEL=2`, `CARGO_PROFILE_DEV_DEBUG=0` (debug assertions on).

## 1. Result

| | Full run | After the reruns of s2 |
|---|---:|---:|
| Rust tests with a skipped check | 10 | 4 |
| Rust failures | 9 | 0 |
| Python | 5441 passed, 21 skipped | 1 data skip |

Still not run: `libdsp` fixture (2, needs the CCES library), `NS4_SALAMANDER_SFZ` (1), the golden pin file `.reference/golden/lle-golden.txt` (1; writing it here would only compare the engine with itself), the SHARC listing `core2.txt` (Python, 1). `#[ignore]` and opt-in tests were not run.

## 2. The 9 failures were fixtures

One `NS4_LLE_DIR` has one `arm/eeprom.bin`, and tests expect different programs in it. The first run used an empty store. All 9 pass with these:

| Test | `arm/eeprom.bin` holds | Also needs |
|---|---|---|
| `fx_effect` reverb, `fx_pump_self_start`, `live_audio` | `B3 Old Forest` | |
| `sy_frames_native`, `sy_pitch_writer`, `sy_sample_loop` | `B3 Old Forest` | `arm/sample.nsmp4` = `Ac Guitar Finger_ST Mart 4.1`, `eeprom-sample.bin` = `Acoustic Guitar` |
| `isr_chips` PNO core 2 | `Astoria Grand` | `scripts/` captured from `Astoria Grand` |
| `lle_engine_run` voice core | `Acoustic Guitar` | `NS4_LLE_SAMPLE` |
| `lle_bridge` bridge off | any | `NS4_WAVE_TABLES` **unset**: the pinned hash was recorded without it |

The four skips closed by reruns: `sample_voice_fw` (3, `NS4_LLE_FLASH_IMAGE` = the bank), `arm_bench` (`NS4_ARM_UPDATE_168`), `lle_handshake_checks` (`NS4_LLE_MSGS` from `lle_engine_run --dump-msgs`), plus `pedal_jack_fw` with `Acoustic Guitar` as `eeprom.bin`.

## 3. Building the directory

The layout is in `nord_lle::load`; the recipe for the chip images is [sample-pitch-census](sample-pitch-census.md) s10. On top of it:

| File | How |
|---|---|
| `SMP/core1_sram.bin` | `tools/ns4_dsp_raw.py` on image 4 |
| `arm/eeprom-{sample,piano,organ,blank}.bin` | `tools/make_program_eeprom.py` |
| `arm/boot_log.jsonl`, `scripts/` | `tools/arm_bulk_tables.py capture`, `tools/lle_core_scripts.py capture` |
| `arm/sample.nsmp4`, `arm/piano.npno` | `ns4 backup <bank> --extract` |
| `NS4_PRU0` | `tools/pru_delay.py extract` |

## Implications

No firmware gated test fails on `main` once its fixture is right. The directory cannot satisfy every test at once, so a single full run always reports false failures.

## Follow-ups

Bean `ns4-gx7f`: give each test its own EEPROM file and make `bridge_off` independent of `NS4_WAVE_TABLES`.
