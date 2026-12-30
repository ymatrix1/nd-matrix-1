# LLE DSP read-back: on by default in `lle_engine_run`, FX words served

- **Checked:** 2026-12-29
- **Sources (local, never committed):** OS v1.66 ARM and SHARC images (container fnv1a64 `5fd75f195e3671be`), factory bank v1.66 programs `Astoria Grand`, `Stereo Wah Clav`, `B3 Old Forest`, `Acoustic Guitar`, `Smooth Lead`, `Rotor EP`, `Vintage Vox J3` and the pianos `Astoria Grand Lrg 6.1`, `Clavinet D6 6.1`.
- **Question:** which DSP words does the booted ARM read, which of them did the LLE leave unanswered, and what does serving them by default change?

## 1. Method

`lle_engine_run --runs 1 --ticks 6000 --keep-boot-ports --volume 127 --note-on 1500:60:100 --note-off 4500:60 --cc 1200:4:127 --fx-reverb off --fx-routing firmware --master-clock --return-log 200000`, `NS4_LLE_FIR_ACCEL=1`; a piano program also binds its file (`--library`, `--npno`). `B3 with FX` adds `--fx-reverb 5 --cc 2500:1:127 --pc 4000:3 --note-on 5000:64:100`. Before: `main` at `b4922993`. After: this change. `Acoustic Guitar` (no `--sample`) and `Rotor EP` (its piano not bound) are silent in these runs: only their reads and digests count.

## 2. Reads seen

| Read | ARM `lr` | Served before this change | Now |
|---|---|---|---|
| SMP voice meters `DM 0x92772..` | `0xC00B6BB4`, `0xC00B6CAC` | with `--live-return` | by default |
| SMP voice status `DM 0x92525`, `0x92531`; `0x92846`, `0x9287C`, `0x930B6` | `0xC00B6494`, `0xC00B658C`, `0xC00B5D3C` | with `--live-return` | by default |
| Master Clock, PNO core 1 `DM 0xB0164`, `0xB0168` | `0xC023DED8` | `--master-clock` or `--live-return` | by default |
| PNO core 1 `DM 0xB2F1C`, `0xB2F1D` | `0xC020D484`, `0xC020D654` | with `--live-return` | by default |
| Note-on peeks `DM 0xC1DDC..F` (seen with `Acoustic Guitar`) | `0xC01B1CB8`, `0xC01B1CD4`, `0xC01B1CF0` | with `--live-return` | by default |
| **FX core 1** `DM 0xB0159` (`0x282C0564`), `DM 0xB01A1` (`0x282C0684`) | `0xC01151B4` | **never**: the address was not resolved to a core | by default |

The FX words were wanted as `(comm 0, core 0, 0x282C0564)`, which no node owns. `resolve` now applies the `0x28000000` alias to comm 0, as `route::classify` does for the ARM's writes (`tools/arm_dsp_return.py` had the same rule and is changed with it).

In a temporary instrumented run (not committed) of `Astoria Grand` and `B3 Old Forest`, 3,000 ticks, 756 and 750 logged reads with `--live-return` gave the same word as the core's data memory after the tick: 0 differences. A synchronous read inside the ARM hook was not built: nothing here needs it.

## 3. Before and after

Host levels in dBFS, RMS before and after the first note off (tick 4,500). Digests are `lle_engine_run`'s. All VERIFIED (one run each).

| Run | Held, before / after | After note off, before / after | Host buffer | ARM state | DSP cores that differ |
|---|---|---|---|---|---|
| Astoria Grand | -31.66 / -31.66 | **-27.17 / -33.89** | **differs** from 0.189 s (peak -18.89 / -21.13) | differs | `smp`, `fx1` |
| Stereo Wah Clav | -33.65 / -33.65 | -45.77 / -45.77 | identical | differs | none |
| B3 Old Forest | -32.03 / -32.03 | -41.00 / -41.00 | identical | identical | none |
| B3 with FX | -32.87 / -32.87 | -123.15 / -123.15 | identical | identical | none |
| Smooth Lead | -41.31 / -41.31 | -39.08 / -39.08 | identical | identical | none |
| Vintage Vox J3 | -46.84 / -46.84 | -49.49 / -49.49 | identical | identical | none |
| Acoustic Guitar, Rotor EP | silent | silent | identical | identical | none |

| Control | Result |
|---|---|
| After with `NS4_LLE_LIVE_RETURN=0` against before | every digest and core equal, 8 of 8 |
| After (default) against before with `--live-return` | every digest and core equal, 8 of 8: the FX words are now fetched but changed nothing in these runs |

The Astoria Grand change is the piano key-up following the meters ([lle-live-return-piano-keyup](lle-live-return-piano-keyup.md) s2).

## Implications

- Piano releases from `lle_engine_run` without `--live-return` made before this change were played with a stubbed meter read.
- The census oracle already passed `--live-return` to piano runs; its other runs now get the layer too. Its stamp holds the binary's hash, so old work directories are not mixed.
- The library, `lle_golden` and its pins are unchanged.

## Follow-ups

1. Still one tick late, and the first read of a new word answers 0 (D1493).
2. The rotor phase `DM 0xB2F23` was not read in any run: a speed change needs the panel (`ns4-t6qa`).
3. `lle-engine.md` still describes the layer as opt-in and FX reads as not served; it is left to after pull request 2014, which edits that file.
