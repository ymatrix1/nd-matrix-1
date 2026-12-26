# LLE oracle speed: which execution tier the tools use

- **Checked:** 2026-12-24.
- **Sources (local, never committed):** OS v1.66 (`tools/nord_os_urls.py 1.66`, container fnv1a64 `5fd75f195e3671be`), images and boot log built as in [lle-keybed-uart2](lle-keybed-uart2.md) s3 (`tools/arm_bulk_tables.py capture`), factory programs "B3 Chords n Solo", "B3 Old Forest" and "Astoria Grand" put into EEPROM images with `tools/make_program_eeprom.py`. Host: 4 vCPU Linux x86_64 container, Rust 1.100.0, release build with `--features sb-native`.
- **Question:** which of `interp`, `uop` (`--sharc-tier`), `sb`, `sb-native` (`--arm-tier`) is fastest with an identical digest?

## 1. Whole machine with sound

```bash
lle_engine_run --dir IMG --boot-log IMG/boot_log.jsonl --volume 127 --runs 1 --ticks 8000 \
  --note-on 2000:60:100 --fx-routing firmware --arm-tier A --sharc-tier S
```

Wall time of the tick loop in seconds, median of 3 interleaved rounds (min to max).

| `--arm-tier` | `--sharc-tier` | B3 Chords n Solo | B3 Old Forest |
|---|---|---:|---:|
| `baseline` | `interp` | 34.81 (34.65 to 36.66) | 29.52 (28.94 to 31.24) |
| `baseline` | `uop` | 23.68 (23.07 to 25.07) | 21.78 (20.59 to 22.68) |
| `sb` | `interp` | 35.24 (34.13 to 40.16) | 30.32 (29.74 to 31.20) |
| `sb` | `uop` | 23.83 (23.23 to 26.25) | 20.84 (20.74 to 21.90) |
| `sb-native` | `interp` | 34.59 (34.58 to 37.57) | 31.68 (29.36 to 31.86) |
| `sb-native` | `uop` | 24.30 (23.40 to 24.69) | 21.06 (20.75 to 21.99) |

| Program | Digest, all 18 runs (whole, parts and nodes) | Host buffer |
|---|---|---|
| B3 Chords n Solo | `94b8f3970543f936` | 10,848 non-zero samples, peak 0.013075 |
| B3 Old Forest | `73c2827ea51bda8a` | 10,848 non-zero samples, peak 0.018768 |

Astoria Grand gives a silent host buffer on this command (no piano library bound), so it is not used.

- `uop` is 1.36x to 1.47x faster than `interp`. EMPIRICAL, one shared container.
- ARM0 is about 1.4 to 1.7 s of each run (idle skipping covers most ticks). `sb` and `sb-native` show no gain above the spread; the median ARM time was higher than `baseline` (1.54 to 1.72 s against 1.43 to 1.47 s).
- `sb-native` did not run native code here: `native_active` is false, because `NATIVE_TARGET_PROVEN` is Windows x86_64 only. These rows are `sb` again. Windows is not measured.

## 2. `lle_golden`

`lle_golden --dir IMG --scenario SC --ticks 3000 --pins P --write --sharc-tier S`, process wall time, median of 3.

| Scenario | `interp` | `uop` | Pin file |
|---|---:|---:|---|
| `pno-key` | 8.74 s | 6.83 s | byte-identical in all 6 runs |
| `sy-key` | 5.10 s | 4.78 s | byte-identical in all 6 runs |

`lle_golden` has no `--arm-tier`.

## 3. Identity with the options the tools use

One run per tier, `interp` against `uop`, all equal (report text minus timing lines, WAVs, message dumps, DM trace, pin files):

| Run | Options |
|---|---|
| `lle_engine_run` | `--keep-boot-ports --synth-tap --master-clock --sample --probe --wwatch --rwatch --arm-count --delivery --dump-msgs --wav` |
| `lle_engine_run` | `--fx-routing firmware --trace-smp-voice`, `NS4_LLE_BOOT_POOLS`, `NS4_LLE_CORE_ALIAS`, `NS4_LLE_STRIP_TX` |
| `lle_engine_run` | `--fx-reverb 3 --smp-bus-tap`, plus the environment of the next row |
| `lle_golden` | `NS4_LLE_FIR_ACCEL`, `CORE_ALIAS`, `STRIP_TX`, `FX_INSTALL`, `SYNTH_TAP`, `SY_LAYERS`, `TEMPO_BPM`, `BOOT_POOLS`, `DM_POKE`, `DM_COPY`, `DM_TRACE` |

Added after `main` took the note-off fix of #1482, same method, all equal, host output not silent except where noted:

| Run | Program and options | Output compared |
|---|---|---|
| Piano, `lle_engine_run` | Astoria Grand, `--library --library-layer A --library-bind-after --npno --smp-bus-tap --note-off`, `NS4_LLE_FIR_ACCEL` | report, WAV, message dump |
| Piano, `lle_golden` | `smp-key` 6000 ticks, with and without `NS4_LLE_SMP_NO_BUS_TAP` | report, pins, WAVs, posts |
| Sample style | Ghost Melody, `--sample --sample-sty --dsp-message --probe` | report, WAV, message dump |
| Voice dump | Smooth Lead, `--synth-tap`, `NS4_LLE_SY_LAYERS`, `NS4_VOICE_DUMP` | report, WAV, dump (325,440 bytes) |

Not verified: other programs, pianos and samples, other OS versions, and `--library-second`, `--sy-service-feed`, `--irq-tick-step`, `--boot-gpio-ready` and `--trace-sy-store`. `sy-key` with the environment of the last row of the first table stops with the same error on both tiers, so it shows nothing about audio.

## Implications

- A finished `uop` render is reused only while `uop` is asked for; an interpreter render is reused on any tier. The full census stamp names the tier, so a work directory of another tier is refused.
- The tools that run `lle_engine_run` or `lle_golden` pass `--sharc-tier uop` (`tools/lle_tiers.py`) and leave the ARM tier at `baseline`. `NS4_ORACLE_SHARC_TIER=interp` selects the interpreter again.
- The binaries keep `interp` and `baseline` as defaults. `lle_sensitivity.py` stays on `interp`: it mutates source, and a mutation in the interpreter must reach the run.

## Follow-ups

- Measure `sb-native` on Windows x86_64.
- With several DSP threads ([threaded-bus](threaded-bus.md) s6) the gain of `uop` was smaller; not re-measured here.
