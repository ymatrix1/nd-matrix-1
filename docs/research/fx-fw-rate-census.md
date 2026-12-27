# The censuses with the FX cores at the firmware pass rate

- **Checked:** 2026-12-24, OS v1.66, release binaries of `a6cfb0e7` (the D1520 code merged with `main`), 384 factory programs.
- **Sources (local, never committed):** the factory bank and OS images; `tools/lle_full_census.py`, `tools/lle_census_metrics.py`, `tools/lle_fx_same_input.py`. Data (numbers and program names only, D20, D128): [fx-fw-rate-census.csv](data/fx-fw-rate-census.csv).
- **Question:** what changes in the full-sound and same-input censuses with `NS4_LLE_FX_FW_RATE=1` (D1520, bean `ns4-fxpr`)?

Every number is **EMPIRICAL**: one run of each. The oracle is not the instrument. Gaps are native minus oracle; limits as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md).

## 1. Short answer

1. With the switch the oracle calls a piano Spin unit once per 2.00 frames, 100% of the signal (4.00 and 50% without it).
2. **Same input:** level and colour gaps improve on more programs than they worsen. Tail gets worse on more than it improves; width is even.
3. **Full sound:** no overall change. 8 programs improve by more than one score unit and 8 worsen.
4. **Time Warp Saw** was mostly the pass rate in level: same-input level -14.5 to -2.3 dB.
5. The switch is not ready to be the default on this evidence alone.

## 2. Control

| Renders | Total | Bit identical between the two runs |
|---|---:|---:|
| Piano only programs (assumed routing, switch has no effect) | 163 | 163 |
| Firmware routing | 601 | 0 |

All 764 renders of each run finished. A few attempts failed in under a second with a missing image link or a missing FX core and passed on retry (ASSUMED: two workers sharing a scratch directory; not investigated).

## 3. Same input (157 programs with one sounding source)

| Engine | Programs | Within limits, default / switch | Colour dB | Level dB |
|---|---:|---:|---:|---:|
| all | 157 | 106 / 105 | 1.3 / 1.1 | 0.0 / 0.0 |
| piano (not affected) | 62 | 32 / 32 | 3.0 / 3.0 | -0.9 / -0.9 |
| synth | 49 | 36 / 35 | 1.2 / 1.1 | 0.1 / 0.2 |
| sample | 23 | 20 / 20 | 0.4 / 0.6 | 0.0 / 0.0 |
| organ | 23 | 18 / 18 | 0.3 / 0.3 | 0.0 / 0.0 |

Programs whose absolute gap moves by more than 1 dB:

| Metric | Median absolute gap, default / switch | Better | Worse |
|---|---:|---:|---:|
| level | 0.50 / 0.40 | 12 | 4 |
| colour | 1.30 / 1.10 | 14 | 5 |
| tail | 1.30 / 1.60 | 10 | 17 |
| width | 0.70 / 1.00 | 16 | 15 |

| Program | Score default / switch | Note |
|---|---:|---|
| Time Warp Saw | 4.84 / 2.28 | level -14.5 / -2.3, colour 11.3 / 9.1, tail 10.1 / 13.3 |
| Jazz Guitar II | 5.78 / 3.95 | |
| OD Rock Bass | 6.05 / 4.89 | |
| Flammable AT | 0.82 / 3.96 | largest regression |

## 4. Full sound (384 programs, 373 with a score)

Median score 1.88 default, 1.87 switch.

| Effect alone on the program | Programs | Colour dB, default / switch | Level dB |
|---|---:|---:|---:|
| reverb | 59 | 0.2 / 0.4 | 0.0 / 0.0 |
| amp | 5 | 2.4 / 0.3 | 0.1 / 0.0 |
| delay | 3 | 0.4 / 0.4 | 0.0 / 0.0 |
| Mod 2 | 2 | 2.2 / 1.4 | -0.6 / 1.4 |
| compressor | 1 | 0.0 / 0.0 | 0.0 / 0.0 |

| Program | Score default / switch |
|---|---:|
| Time Warp Saw | 8.80 / 4.75 |
| Arctic Choir Whl | 4.67 / 1.73 |
| Breath Pad | 3.70 / 1.57 |
| Unclocked Pad | 3.13 / 6.23 |
| Crackle n Pd Whl | 1.60 / 4.60 |
| EP Steps | 1.67 / 4.10 (oracle near -83 dB, piano not compared) |

The median level gap of the `sources: sample` group moves from -2.2 to -3.8 dB. Not attributed.

## 5. Reproduce

```bash
cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run --bin fx_same_input
uv run python tools/lle_full_census.py run --work D --lle-dir DIR --backup BK.ns4b
NS4_LLE_FX_FW_RATE=1 uv run python tools/lle_full_census.py run --work F --lle-dir DIR --backup BK.ns4b
uv run python tools/lle_census_metrics.py measure --work D --out default.csv   # and F
uv run python tools/lle_fx_same_input.py --work D --out-dir O --exe target/release/fx_same_input --csv same.csv   # and F
```

Since D1742 the firmware rate is the default: the first of the two `run` commands above needs `NS4_LLE_FX_FW_RATE=0` to render the half rate side.

## Implications

- The effects now run at the rate the firmware runs them, so the same-input census under the switch is the better reference for corners and times. It does not show that the oracle is closer to the instrument.
- A default change would move the renders of every firmware routing program. It needs the regressions explained first.

## Follow-ups

- Explain Flammable AT, Unclocked Pad and Crackle n Pd Whl (the switch against the native effects, unit by unit: `lle_fx_same_input.py --split`).
- The tail gaps that grew: check the delay and reverb times of the native port at the firmware rate.
- The 2:1 output step and the one tick timing between cores are ASSUMED (D1520).
