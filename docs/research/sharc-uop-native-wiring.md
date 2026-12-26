# SHARC uop native tier wired into the engine: equal output, slower

- **Checked:** 2026-12-24.
- **Sources (local, never committed):** OS v1.66 (`tools/nord_os_urls.py 1.66`, container fnv1a64 `5fd75f195e3671be`), images and boot log built as in [lle-keybed-uart2](lle-keybed-uart2.md) s3; factory programs "B3 Old Forest", "B3 Chords n Solo", "Astoria Grand" from the factory bank, stored with `tools/make_program_eeprom.py`. Code: commit `ffae2dd9` (reverted on the same branch). Host: shared 4 vCPU x86-64 Linux container, Rust 1.101.0, release, `--features uop-native`.
- **Question:** with `uop_native_install` called, is `--sharc-tier uop-native` faster than `uop`, with an identical digest?

## 1. What was wired (commit `ffae2dd9`)

| Point | Change |
|---|---|
| `runner/uop_pass/engines.rs::arm_for` | `uop_native_install` after arming, x86_64 only (OQ53) |
| `runner/uop_pass/mod.rs`, after `uop_maintain` | reinstall, only on the thread that armed. Needed: the engine arms by discovery, so no block exists at arming |

## 2. Method

```bash
lle_engine_run --dir IMG --boot-log IMG/boot_log.jsonl --volume 127 --runs 1 --ticks 8000 \
  --note-on 2000:60:100 --fx-routing firmware --arm-tier baseline --sharc-tier S --telemetry T.json
```

Astoria Grand adds `--library "Astoria Grand Lrg 6.1.npno"`. 5 interleaved rounds. `native, inline` is a local, uncommitted build with `families |= FAM_MOVE | FAM_FLOW | FAM_FIXED`; `native` is the engine as it asks (`families = 0`, call-threaded).

## 3. Exactness

| Program | Ticks | Tiers compared | Digest (whole run) | Host buffer |
|---|---:|---|---|---|
| B3 Old Forest | 8000 | `interp`, `uop`, `native`, `native, inline` | `66eb75d8a3ccc9c9` | peak 0.018768 |
| B3 Chords n Solo | 8000 | the same four | `8234181021c1a882` | peak 0.013075 |
| Astoria Grand | 8000 | the same four | `1d7dce6fbf91a99e` | peak 0.000110, 552 non-zero samples |
| B3 Old Forest | 48000 | `uop`, `native` | `9640c995ec9ce9c0` | |

Native blocks ran: 47,209,032 of PNO core 1's 52,416,073 uop steps (B3 Old Forest, 8000 ticks).

The Astoria Grand output is very quiet, and it comes from the SMP chip, which stays on the interpreter in every tier. It is weak evidence for the piano.

## 4. Time

Wall time of the tick loop in seconds, median (min to max). EMPIRICAL.

| Program | Ticks | Runs | `uop` | `native` | `native, inline` |
|---|---:|---:|---|---|---|
| B3 Old Forest | 8000 | 5 | 9.71 (9.04 to 11.27) | 15.45 (14.78 to 17.63) | 18.06 (17.08 to 18.77) |
| B3 Chords n Solo | 8000 | 5 | 10.93 (10.33 to 13.50) | 17.31 (16.37 to 22.00) | 18.82 (18.43 to 21.76) |
| Astoria Grand | 8000 | 5 | 13.41 (12.83 to 14.07) | 19.15 (18.28 to 21.34) | 21.80 (18.56 to 23.27) |
| B3 Old Forest | 48000 | 3 | 56.36 (53.30 to 60.28) | 71.77 (69.82 to 71.99) | not run |

Median pass p50 in microseconds, `uop` / `native` (histogram bucket upper bounds):

| Program | Ticks | PNO core 1 | PNO core 2 |
|---|---:|---|---|
| B3 Old Forest | 8000 | 524 / 623 | 123 / 205 |
| B3 Chords n Solo | 8000 | 557 / 623 | 188 / 279 |
| Astoria Grand | 8000 | 524 / 590 | 188 / 254 |
| B3 Old Forest | 48000 | 557 / 590 | 127 / 197 |

- `native` is 1.43x to 1.59x slower at 8000 ticks and 1.27x slower at 48000.
- Two costs. Compiling: the longest pass of a native node is 0.2 to 0.9 s, against about 10 ms or less on `uop`. Running: the median pass is slower too, so a longer run does not pay the compile back.
- The inline families do not help.
- The cause of the slower passes was not profiled. The synthetic gains of [sharc-uop](../specs/sharc-uop.md) s12.4 (host instructions on two hand-made workloads) do not carry over to wall time here.

## Implications

- The install call stays out of `arm_for`: no gain, and the OQ53 gate (macOS arm64) is still open.
- `--sharc-tier uop` remains the fast tier.

## Follow-ups

- Profile a steady native pass on PNO core 2 (largest ratio) before any further wiring: entry overhead per block, chain length, `native_after` calls.
- Not measured: Windows, arm64, a quiet machine, a piano program that is loud on the SHARC cores.
