# The timed-ramp release in the LLE: the voice gain read was answered 0

- **Checked:** 2026-12-29
- **Sources (local, never committed):** OS v1.66, factory restore `.ns4b` v1.66, `lle_engine_run` with the options of `lle_full_census.oracle_config`, `ORACLE_ENV` and `--live-return`; factory program `Live CP Grand` (sound `EGrand 3 Sml`, release type 1), effects off, note 60, velocity 100, note off at tick 9,500 of 33,500.
- **Question:** does the LLE play the timed-ramp release ([piano-ramp-release](piano-ramp-release.md))?

## Result

| Item | Result | Tag |
|---|---|---|
| Reads | At note off the release routine reads the gain `L` of each voice once: SMP DM `0x92857`, `0x9288D`, `0x928C3` (field `F15` of records 0, 1, 2), `lr 0xC00B631C` | VERIFIED (run, `--return-log`, `--arm-count 0xc00b6318`: 3 calls) |
| Before | `--live-return` fetched a word only after the ARM's first read of it, so all three reads answered 0 (`known false`). The step `-L / n` was 0 and the released note never ended | VERIFIED (run) |
| Fix | The `F15` words of all 114 records are fetched from the start, as the level ring already was (`crates/nord-lle/src/live_return.rs`). With the ring that is 171 of the layer's 256 words | test `the_voice_gain_words_are_fetched_from_the_start` |
| Other programs | Dry renders of `White Grand`, `Classic Wurly`, `Classic Wah Clav` and `Chamber Upright` are byte identical with and without the fix | EMPIRICAL (run) |

Level after the note off, dB over the 40 ms held before it:

| ms | 10 | 30 | 50 | 80 | 100 | 150 | 200 | 250 | 300 | 400 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| LLE before | -3 | -3 | -3 | -4 | -3 | -2 | -1 | -1 | -2 | -2 |
| LLE after | -6 | -3 | -1 | -6 | -10 | -21 | -38 | -50 | -55 | -71 |
| Native default | -3 | -6 | -7 | -11 | -14 | -18 | -23 | -29 | -34 | -46 |
| Native `--firmware-piano-release-time` | -4 | -9 | -8 | -14 | -18 | -33 | -55 | -54 | -57 | -81 |

Mean absolute gap to the fixed LLE, 10 ms windows floored at -60 dB, native default / release time:
0 to 180 ms 3.5 / 7.6 dB, 100 to 300 ms 12.7 / 9.6 dB, 300 to 600 ms 8.5 / 0.7 dB. EMPIRICAL
(one program, one note).

## Implications

- LLE release measurements of the five ramp sounds (DX RubbaTines, DX7 FullTines, DigiGrand 2, EGrand 3, Ital Harpsich) made before this change held the note and are not valid. Factory programs: 9 use one.
- The port's ramp now has an oracle. It ends the note as the LLE does, but falls sooner in the first 200 ms. The SMP update rate (ASSUMED), the one tick delay of the live read and the key-up sample are not separated here.
- `--firmware-piano-release-time` stays opt-in.

## Follow-ups

1. The same run shows other words read before the layer had fetched them (DM `0x92525`, `0x92531`, `0x92846`, `0x9287C`, `0x928B2`, `0x930B6`). What the ARM does with them is not traced.
2. Compare the ramp with the LLE on the other four ramp sounds.

## Reproduce

```bash
python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --only-file ONE.txt
lle_engine_run ... --live-return --return-log 200000 --arm-count 0xc00b6318
```

`ONE.txt` holds `Program/Bank B/Live CP Grand.ns4p`; the census note needs `TICKS = 33500` for the tail above.

## Together with the live layer on by default

Since D2033 `lle_engine_run` turns the layer on by itself, so the 114 words are fetched in every run with a booted ARM. The eight runs of [lle-dsp-read-back-default](lle-dsp-read-back-default.md) s1, `main` at `2dfaa5e4` against the same with this change (2026-12-29, one run each, VERIFIED):

| Run | Digest and every core | Host WAV | Live words wanted, `main` / with this |
|---|---|---|---|
| Astoria Grand | equal | identical | 62 / 176 |
| Stereo Wah Clav | equal | identical | 59 / 173 |
| B3 Old Forest | equal | identical | 57 / 171 |
| B3 with FX | equal | identical | 59 / 173 |
| Acoustic Guitar | equal | identical | 70 / 184 |
| Smooth Lead | equal | identical | 57 / 171 |
| Rotor EP | equal | identical | 58 / 172 |
| Vintage Vox J3 | equal | identical | 57 / 171 |

At most 184 of the layer's 256 words are wanted in these runs. The programs are the census copies of the factory programs, and both sides used the same images, so these digests are not those of the earlier note.
