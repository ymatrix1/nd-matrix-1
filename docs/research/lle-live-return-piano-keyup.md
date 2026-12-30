# LLE key-up with the live voice meters (`--live-return`)

- **Checked:** 2026-12-28
- **Sources (local, never committed):** factory restore `.ns4b` v1.66, OS v1.66 ARM and SHARC images cut as in [a52-end-to-end](a52-end-to-end.md), a factory restore EEPROM built by `tools/arm_store.py`, `lle_engine_run` with the options of `lle_full_census.oracle_config`, `ORACLE_ENV`.
- **Question:** does the LLE answer the ARM's voice meter read (`0xC0066E64`, SMP `DM 0x92772..`) well enough for its piano key-up to follow the meters (bean `ns4-t6qa`)?

## 1. The read

`--live-return` (D1493) already copies SMP `DM 0x92772..` into the ARM's return source after every tick, from tick 0. In a `Velvet Grand` run (note 60, velocity 90, released at 0.25 s, `--return-log 40000`) the function `0xC00B6B34` is entered 5 times (`--arm-count`) and its reads of the ring are answered from the core (`known true`, `lr 0xc00b6bb4`). VERIFIED (run).

## 2. Held note, then release

`Velvet Grand` with effects off, note 60, velocity 90. `jump` is the loudest 10 ms of the first 100 ms after note off, both columns in dB over the 40 ms before it. The two runs of each hold are sample identical up to note off.

| Held | jump, stubbed read | jump, live read | 100 to 300 ms, stubbed | 100 to 300 ms, live |
|---:|---:|---:|---:|---:|
| 0.25 s | +9.4 | -0.9 | -6.0 | -17.6 |
| 2 s | +7.7 | -2.5 | -7.7 | -29.5 |
| 4 s | +15.7 | -1.1 | +0.3 | -29.6 |

With the stubbed read the release is louder than the held note. With the live read it is not. EMPIRICAL (one run each, script not committed; the windows are those of `tools/lle_piano_release.py`).

## 3. Other results, rechecked

Census note (60, velocity 100, off at tick 9,500), dry variant, factory programs, without and with `--live-return`. Level of everything after note off, RMS.

| Program | Sources | Without | With |
|---|---|---:|---:|
| White Grand | piano | -29.5 | -45.1 |
| Felt Upright | piano | -29.7 | -38.4 |
| Spin EP Whl | piano | -31.2 | -45.0 |
| Stereo Wah Clav | piano | -51.0 | -51.0 (bit identical) |
| B3 Chords n Solo | organ | -49.9 | -49.9 (bit identical) |
| Vintage Vox J3 | organ | -64.9 | -64.9 (bit identical) |
| B3 Old Forest | organ, sample | -53.8 | -53.8 (bit identical) |

Level before note off is equal in all seven.

| Finding made with a stubbed read | State |
|---|---|
| Key-up input `X` reads 5 ([piano-keyup-release-swell](piano-keyup-release-swell.md) s4, s5) | Superseded by s7 there; the LLE now agrees (s2 above) |
| Piano release levels of LLE censuses and `lle_piano_release.py` runs made before this note | Stubbed key-up: rerun before using the tail or release columns |
| String Res never ran in the factory censuses ([piano-resonance-voices](piano-resonance-voices.md)) | Census piano runs now pass `--live-return`; no held-level change in the three piano programs above |
| Rotor phase `DM(0xB2F23)` answered 0 ([arm-part-activation](arm-part-activation.md)) | Not rechecked: the organ rows above play about 0.6 s with no speed change, and the unicorn harness still stubs the read |
| Other constants recorded from unicorn harness runs | Not rechecked: those harnesses have no DSP to read |

## Implications

- The census oracle passes `--live-return` to every run that binds a piano (`NS4_LLE_LIVE_RETURN=0` opts out). Its oracle stamp changes, so old work directories are not mixed with new renders.
- `lle_engine_run` itself and `LleEngine` keep the layer off (D1493). **Since 2026-12-29** `lle_engine_run` turns it on by default and serves FX reads ([lle-dsp-read-back-default](lle-dsp-read-back-default.md), D2033); `LleEngine` still keeps it off.

## Follow-ups

1. A rotor stop and start with `--live-return`, to close the rotor phase row.
2. The limits of D1493 stay: one tick late, reads that name no core (FX) are not served, a word the ARM wrote keeps the ARM's value.
