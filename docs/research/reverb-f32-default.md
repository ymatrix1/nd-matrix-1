# Program reverb in `f32` against the 40-bit path

- **Checked:** 2026-12-26.
- **Sources:** `main` @ `e6a25931` against the same tree with `FirmwareFx::reverb_f32` on; factory backup v1.66 and OS v1.66 update file (local, never committed); Linux x86-64 KVM guest, 4 vCPUs, release build, one thread. Bean `ns4-c882`.
- **Question:** what changes, and what does it save, when the firmware reverb computes in single precision?

## Method

| Part | How |
|---|---|
| Difference | each of the 384 factory programs rendered twice (with and without `--legacy-reverb-f32`): 10 keys at velocity 100 and the sustain pedal for 3 s, then released, 20 s in all, 48 kHz. Windows of 100 ms. A temporary tool, not committed |
| Tails | every model, colour and variation through `LayerFxChain`, 120 s after a 0.1 s noise burst at two levels (temporary probe); `every_type_and_colour_dies_in_f32_and_follows_the_40_bit_path` keeps a 30 s form of it |
| Block time | `program_cost` (400 blocks of 128 frames) over all programs, one pass each; `ns4 bench` 1500 blocks, median of 5 alternated runs |
| Opt-out | `program_cost --legacy-reverb-f32` hashes equal `main` for 384 of 384 programs |

## Difference

362 programs use the program reverb (31 combinations of model, colour and variation, all six models). 7 of them render bit identical; the 22 without reverb are bit identical too.

| Measure over the 362 | median | 95th percentile | worst |
|---|---|---|---|
| Difference signal against the signal, whole render | -95 dB | -81 dB | -74 dB |
| Difference signal in any 100 ms window | -115 dBFS | -102 dBFS | -95 dBFS |
| Same against the window's level (windows above -80 dBFS) | -48 dB | -33 dB | -25 dB |
| Level change of a window (above -100 dBFS) | 0.01 dB | 0.05 dB | 0.12 dB |

No program's level moves by more than 0.12 dB and the difference stays under -94 dBFS, so no program is expected to be audibly different. No listening test was run, and one performance per program was rendered.

## Tails and denormals

- No stuck tail or limit cycle: in all 36 model, colour and variation settings the `f32` tail decays with the 40-bit one. The multi-tap types reach exact zero; the Spring routine reaches about 3e-37 after two minutes in both formats.
- One program differs late in the tail: B3 Meditation II reads 8e-7 (-122 dBFS) in `f32` and 1e-10 in 40 bits in second 20; both read 9e-18 at 40 s and 8e-31 at 80 s.
- No denormal cost seen: the `f32` format flushes its own results below the smallest normal number, and the render ran with flush to zero as the audio threads do (D441). Blocks after the release are cheaper in `f32` (median 0.67 to 0.57 ms). Without flush to zero it was not timed.

## Block time (ms per 128 frame block)

| All 384 programs, one thread | 40 bit (`main`) | `f32` |
|---|---|---|
| mean: median / 95th percentile / max | 0.94 / 1.87 / 2.67 | 0.83 / 1.64 / 2.09 |
| p99: median / 95th percentile / max | 1.21 / 2.53 / 4.08 | 0.95 / 1.86 / 3.58 |
| programs with mean > 1.6 ms | 49 | 21 |
| programs with p99 > 2.6 ms | 19 | 3 |
| per program mean ratio, median | | 0.91 |

| `ns4 bench` | FX workers | mean: `main` | `f32` | p99: `main` | `f32` |
|---|---|---|---|---|---|
| worst | 0 | 3.13 | 2.84 | 4.79 | 4.14 |
| worst | 3 | 1.19 | 1.14 | 2.17 | 1.95 |
| worst-fw-spin | 0 | 3.66 | 3.45 | 4.87 | 4.38 |
| worst-fw-spin | 3 | 1.47 | 1.25 | 2.56 | 2.08 |
| typical | 0 | 0.94 | 0.81 | 1.24 | 1.07 |
| typical | 3 | 0.58 | 0.51 | 1.08 | 0.88 |

`ns4 bench` output hashes change with the default (`worst` `0x91aec87fd5c563b2` to `0xc6953b282ab0d763`, `worst-fw-spin` `0xd65f69afbd166602` to `0x2d1bc21f22031057`, `typical` `0x54600109289f4184` to `0xcf7ed7aa73b64d3c`). Measured without the AVX2 build of #1722.

## D22 guard on the merged tree (2026-12-27)

`main` @ `9a02c50a5` against this branch merged with it. Factory backup and OS update file v1.66, Part A demo video and three lesson clips (local, never committed), Linux x86-64, release build. "Before" on the clips is the branch with `--legacy-reverb-f32`; its 11 Part A renders equal the `main` renders sample for sample. EMPIRICAL (lossy YouTube audio, assumed velocity).

| Check | Before | `f32` |
|---|---|---|
| `synth_validate.py`, `strip+st+tbl`, mean score of 17 clips | 3.4312 | 3.4312 |
| Clips whose score, presence, RMS or brilliance moves (reported precision) | | 0 of 17 |
| Part A renders that differ in samples | | 9 of 11 (peak difference at most -70 dBFS) |

The six lesson clips are dry `ag_synth` renders, so they cannot hear this switch. The two clips over the D22 bar against `legacy` (`mega_line` presence, `sci_fi_80s` RMS) are the same before and after.

`program_sweep`, all 384 programs, 2 s each, defaults and `--firmware-all --firmware-routing`, with `NS4_WAVE_TABLES`:

| Measure (same in both modes unless split) | `main` | `f32` |
|---|---|---|
| Programs with NaN, Inf or silent output | 0 | 0 |
| Programs with clipped samples, defaults / firmware | 2 / 6 | 2 / 6 |
| Programs with clamped frames, defaults / firmware | 3 / 9 | 3 / 9 |
| Largest RMS change of a program | | 0.00006 dB |
| Largest peak change of a program | | 0.0005 dB |

No program's clip or clamp count changes. 30 of 384 programs give identical statistics in each mode.

`render_hash` (D22 criterion 3): `dab75e16e0a475d4ad640218e5d8ad764a396ef0ef2758e1bf71fa968faa9796` to `4c2f0e8d1a1037d6825132be2312b5142076ae8c79dc749d65e715fadf07caae`. Segments `engine` and `fx` change; `synth`, `organ` and `piano` do not.

## Implications

- The default output is no longer word for word with the DSP. `--legacy-reverb-f32` is, and `tests_fw_rvb_golden.rs` and `tests_fw_rvbm_golden.rs` still check that path.
- `FirmwareOptions::apply_exact` runs on the audio thread, so every chain reserves both formats and a change only swaps and clears them (`tests/no_alloc_audio_path.rs`). The spare pair adds about 156 KB a chain, 1.2 MB over the eight.

## Follow-ups

- Not done: a listening test, Windows, macOS, aarch64, a DAW.
