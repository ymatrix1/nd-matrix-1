# Piano attack, release, Unison and level against the LLE, with the live key-up

- **Checked:** 2026-12-29 (`main` `b4922993`)
- **Sources (local, never committed):** OS v1.66 (ARM and SHARC images, `NS4_WAVE_TABLES`), factory restore `.ns4b` v1.66. `tools/lle_piano_release.py`: the factory programs whose only sound is piano layer A, note 60, velocity 100, note off at tick 9,500 of 33,500, every effect off, the LLE through the SMP post stage with `--live-return`.
- **Question:** the release switches were last judged before the key-up read the note's level ([piano-keyup-release-swell](piano-keyup-release-swell.md) s7, D1912). What do attack, release, Unison and level look like against the LLE now?

All rows are EMPIRICAL: one note, one velocity, against the LLE, not against the instrument. 67 programs: `Live CP Grand` and `Unstable CP` are left out because their sound uses the timed-ramp release, which the LLE at this commit does not play ([piano-ramp-release](piano-ramp-release.md)).

## 1. Release

Gap: mean absolute difference of the 10 ms level curves (dB over each side's held level, floored at -60 dB). Closer and further: the gap moves by more than 1 dB from the default.

| Span after note off | Default: median / mean | Release time | Shaped release | Both |
|---|---|---|---|---|
| 0 to 180 ms | 7.6 / 11.2 | 3.1 / 10.2, 21 closer, 3 further | 3.2 / 3.6, 28 closer, 0 further | 2.3 / 2.5, 49 closer, 3 further |
| 100 to 300 ms | 14.1 / 17.6 | 3.1 / 15.5, 26 / 5 | 2.5 / 4.2, 28 / 0 | 1.4 / 2.1, 54 / 5 |
| 300 to 600 ms | 6.4 / 6.1 | 4.3 / 5.3, 16 / 8 | 0.6 / 2.0, 28 / 0 | 0.1 / 1.2, 44 / 8 |

Median 0 to 180 ms by family (the same 67):

| Family (n) | Default | Release time | Shaped | Both |
|---|---:|---:|---:|---:|
| Electric (28) | 20.5 | 20.5 | 2.7 | 2.7 |
| Grand (14) | 3.5 | 2.0 | 3.5 | 2.0 |
| Upright (15) | 4.1 | 2.8 | 4.1 | 2.8 |
| Misc (3) | 7.0 | 1.0 | 7.0 | 1.0 |
| Clavinet (7, shaped by default) | 0.25 | 0.25 | 0.25 | 0.25 |

- The reason to keep the shaped release off for electric pianos ([piano-shaped-release](piano-shaped-release.md): 32 programs further in the tail under the old engine key-up) no longer holds.
- Further with release time: `Pearl Upright`, `Slightly Detuned`, `Chamber Upright`. Not traced.
- Timed ramp, with the LLE read fixed (`fix/lle-ramp-release-read`), 100 to 300 ms gap, default / release time: `Live CP Grand` 12.7 / 9.6, `Unstable CP` 17.7 / 7.7; 0 to 180 ms: 3.5 / 7.6 and 5.2 / 9.7. The port ends the note as the LLE does but falls sooner at first.
- Soft Release: only 1 of these programs changes with `--firmware-piano-soft-release`. Not judged.

## 2. Attack

| Measure (67 programs) | Result |
|---|---|
| 10 to 90 % rise, median LLE / native default | 7.9 / 8.9 ms; median of the per program differences 0.0 ms, 8 programs over 5 ms |

Nothing to port ([piano-attack-fw](piano-attack-fw.md): the firmware has no attack word).

## 3. Unison

The note off starts one plain key-up voice on the ARM, which the engine already does ([piano-unison](piano-unison.md)). `--piano-unison-fw` moves the release curve of 2 programs further (`Slightly Detuned`, `Chamber Upright`) and none closer by this measure, which does not judge width or colour. Opt-in stays.

## 4. Level

Held level, native minus LLE, after removing the median of the run (the LLE host scale is unknown).

| | Default | `--firmware-piano-timbre` |
|---|---:|---:|
| Within 1 dB (of 67) | 49 | 59 |
| Mean absolute gap | 1.09 dB | 0.48 dB |
| Over 3 dB | 6 | 1 |
| Programs closer / further by more than 0.5 dB | | 17 / 0 |

| Program | Default | With timbre |
|---|---:|---:|
| `Stereo Wah Clav`, `Snappy D6` (Timbre Bright) | -10.5 | -2.0 |
| `Classic Wah Clav` (Timbre Mid) | -4.8 | -1.5 |

The Clavinet level gap comes from the assumed Timbre filter. `Rotor EP` (-7.0) stays over 3 dB; its oracle run uses the bus tap ([lle-piano-to-rotary](lle-piano-to-rotary.md)), so it is not the same route as the others.

## Implications

- `--firmware-piano-shaped-release`, `--firmware-piano-release-time` and `--firmware-piano-timbre` are candidates for default. None is flipped here: that needs the D22 guard, which runs only on the owner's computer, and no recording was compared.
- `piano_slew` and the piano chain stay off by the owner's decision.

## Follow-ups

1. Run the D22 guard with the three switches.
2. The three uprights that move further with release time.
3. A recording of one key release of an electric piano and of an upright.

## Reproduce

```bash
export NS4_WAVE_TABLES="<OS v1.66 update .exe>"
cargo build --release -p nord-core --bin ns4 -p nord-tools --bin lle_engine_run --bin lle_census_native
# piano.txt: one `Program/<bank>/<name>.ns4p` per line, piano only
uv run python tools/lle_piano_release.py --bin target/release --lle-dir DIR --backup BK.ns4b \
    --entries piano.txt --work W --json release.json --jobs 2
# level with the firmware Timbre: render the same entries, compare held levels
target/release/lle_census_native BK.ns4b W2 --only-file piano.txt --ticks 33500 --event 1500:on:60:100 \
    --event 9500:off:60 --firmware-piano-timbre
```

The LLE images are built as in [a52-end-to-end](a52-end-to-end.md). The level table with Timbre was computed by a one-off script over the two sets of renders.
