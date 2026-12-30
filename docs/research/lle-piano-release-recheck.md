# Piano note off in the LLE, rechecked: it decays, after a jump at the key-up sample

- **Checked:** 2026-12-24 (`main` @ `6d5b8392`, OS v1.66, release build, `NS4_WAVE_TABLES` set)
- **Sources (local, never committed):** factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, LLE images `target/lle/img`. Rows: `data/lle-piano-release.json`.
- **Question:** does the LLE piano still lack a release, as [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s3 recorded on 2026-12-22 (the level rose after note off), and what can the tail be used for?

## 1. Method

`tools/lle_piano_release.py`: 69 factory programs whose only sound is piano layer A, note 60, velocity 100, note off at tick 9,500 of 33,500 (about 1 s of tail), every effect off. LLE: `lle_engine_run` with the sound bound and `--smp-bus-tap`. Native: `lle_census_native`, default and `--piano-keyup-fw`. Every level is in dB over that side's own held level (40 ms before the note off), so the tap's unknown absolute level drops out. `jump` is the loudest 10 ms of the first 100 ms. EMPIRICAL.

## 2. Result (medians of 69)

| | LLE | native default | native `--piano-keyup-fw` |
|---|---|---|---|
| Jump | +10.1 | -0.7 | +3.1 |
| Programs jumping over 3 dB | 60 | 0 | 36 |
| 100 to 300 ms | -30.2 | -18.6 | -17.5 |
| 300 to 600 ms | -63.3 | -43.4 | -41.8 |
| 600 to 1000 ms | -86.6 | -75.3 | -75.6 |

| Family (n) | jump LLE / default / key-up | 100 to 300 ms LLE / default |
|---|---|---|
| Grand (16) | +11.8 / -0.9 / +4.8 | -2.4 / -19.7 |
| Upright (15) | +8.4 / -0.5 / +4.2 | -8.5 / -18.5 |
| Electric (28) | +10.1 / -0.7 / +1.7 | -39.2 / -18.3 |
| Clavinet (7) | -4.9 / -0.1 / -0.1 | -86.6 / -19.1 |
| Misc (3) | -1.5 / -0.9 / -0.9 | -30.1 / -19.9 |

- **The release exists.** Every family falls after the note off; the Clavinet is silent within 100 to 300 ms. The 2026-12-22 statement holds only for the first moments: the level rises when the key-up sample starts, then falls.
- The jump is where the key-up stroke plays ([piano-release-voice](piano-release-voice.md), [smp-bus-tap](smp-bus-tap.md) s5 measured +6.9 dB on one program). The tap reads before the SMP post stage, so what reaches the output is not known.
- Electric and Clavinet tails are far shorter in the LLE than in the native default. The shaped release for those sounds is in an open pull request (#1457) and was not measured here.
- Grands and uprights are louder than native at 100 to 300 ms (by 17 and 10 dB); the cause is not separated (key-up sample or damper law).

## 3. What this does not settle

- No absolute level and no post stage: the SMP gate words are still closed by the ARM settle job ([golden-audio](golden-audio.md) s22, OQ50, bean `ns4-d83b`). The census routes keep the bus tap.
- No flip of `--piano-keyup-fw`: it is closer on the jump (mean absolute gap 10.2 to 6.6 dB) and not on the tail (within 3 dB on 5 to 7 of 69 programs), and it newly clips 3 factory programs (measured in #1443).
- Half pedal, soft release and layer B were not run.

## 4. Reproduce

Since 2026-12-29 the tool renders the release switches of [piano-release-lle-2026-12](piano-release-lle-2026-12.md) instead of `--piano-keyup-fw` (now the default).

```bash
export NS4_WAVE_TABLES="<OS v1.66 update .exe>"
cargo build --release -p nord-core --bin ns4 -p nord-tools --bin lle_engine_run --bin lle_census_native
# piano.txt: one `Program/<bank>/<name>.ns4p` per line, scene I sections = piano only
uv run python tools/lle_piano_release.py --bin target/release --lle-dir target/lle/img \
  --backup ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" --entries piano.txt \
  --work target/lle/release --json release.json
```

## Implications

- Tails of the LLE piano can be compared relative to the held level. Absolute level, and pedals, still wait for the post stage.

## Follow-ups

1. Run the shaped release (#1457) against these rows once it merges.
2. Find what re-opens the SMP post stage (`ns4-d83b`).
