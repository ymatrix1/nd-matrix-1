# What the LLE's envelope wah hears, and why D1621 saw it sweep lower (bean `ns4-fg03`)

- **Checked:** 2026-12-30, OS v1.66, `main` at `b3fb51b0`, release binaries, `uop` tier.
- **Sources (local, never committed):** OS v1.66 update file and `Nord Stage 4 Factory Restore RevK v1.66.ns4b`; image directory of [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6; `tools/lle_full_census.py`, `tools/lle_wah_probe.py`, `lle_census_native`, `lle_engine_run`.
- **Question:** with `--piano-fx1-front` ([D1621](../decisions/D1621-piano-fx1-word-in-front-of-the-inserts.md)) the three envelope wah programs swept higher than in the LLE, as if the LLE wah heard the piano about 9 dB under its amp and compressor. Where does the firmware apply that level?

## 1. Short answer

| # | Finding | Tag |
|---|---|---|
| 1 | The LLE has no lower level for the wah. A-WAH is the first insert on the piano bus, and its input energy is at the `--piano-fx1-front` level, 6 to 10 dB over the default | EMPIRICAL (s2) |
| 2 | The worse colour came from the oracle. D1621 measured with the FX cores at half the firmware pass rate, the default before [D1742](../decisions/D1742-lle-fx-firmware-pass-rate-default.md). Today's native renders against a half rate oracle give D1621's numbers again; at the firmware rate they do not | EMPIRICAL (s3) |
| 3 | At half rate an FX filter runs at half the sample rate, so the oracle's wah swept about an octave lower | ASSUMED mechanism, from the call rate of [D1520](../decisions/D1520-lle-fx-firmware-pass-rate-opt-in.md) |
| 4 | No port change is needed: the placement and the A-WAH port stay as they are | |

## 2. The wah's input

The ARM links, on FX core 1 (`Classic Wah Clav`, stage records from `DM 0xB64A2`): routine `0x12480F` (A-WAH), input `0xC0470` (piano A bus), context `0xC1946`, ahead of every other stage of that bus. The record of piano B is the same with `0xC0478` and `0xC196C`.

The routine leaves the energy of its last input block in `c[-4]`. The native port's other context words (`c[-29..-5]`, `c[3]`, `c[4]`) equal the LLE's.

Peak of `c[-4]`, note 60, velocity 100. "Bypass" is the gate stand-in D1621 measured with (rocker filter out, [lle-piano-post-stage](lle-piano-post-stage.md) s3), where the Clavinet source matches.

| Program | LLE firmware rate, bypass | LLE half rate, bypass | LLE firmware rate, post stage | Native default | Native front | LLE minus front, bypass (dB) | Dry level gap, bypass (dB) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `Classic Wah Clav` | 0.029334 | 0.026658 | 0.109350 | 0.004126 | 0.033511 | -0.6 | +1.2 |
| `Stereo Wah Clav` | 0.029334 | 0.026658 | 0.258389 | 0.003280 | 0.026641 | +0.4 | +0.1 |
| `Wah EP Ondre J` | 0.020570 | 0.019589 | 0.076344 | 0.004934 | 0.040077 | -2.9 | +1.8 |

- The LLE columns reproduce with `tools/lle_wah_probe.py`. The native columns came from a temporary print of the port's `c[-4]` (not committed), so no committed check covers them.
- Both rates read the same level (within 0.5 dB).
- With the post stage on, the LLE's source is 3 to 10 dB louder than the native one (rocker filter, row choice open: OQ95), so the wah hears more, not less.

**Why the firmware records and the measurement agree.** The ARM puts `1.14` in front of the inserts and `2.5` behind the delay ([fx-delay-bus-and-colour](fx-delay-bus-and-colour.md) s2). An engine sample is the SMP ring times the master words (`0.3732`), so the insert input in firmware units, `1.14 x ring`, is `3.06 x` the engine sample. `--piano-fx1-front` gives the insert `2.85 x`, which is 0.6 dB under. The word behind the delay is not in front of anything: it cancels against the master words. Arithmetic on VERIFIED words; no code change.

## 3. Level and colour against the LLE

Native with three settings against three oracles. Level is the held wet level gap, native minus LLE, less 6.02 dB (DAC doubling). Colour is the census third-octave gap with effects on, dB. "Legacy" is `--legacy-piano-fx1`. EMPIRICAL, one run each.

### 3.1 Oracle at the firmware rate, post stage on (today's default)

| Program | Level default / front / legacy | Colour default / front / legacy | Dry level | Dry colour |
|---|---|---|---:|---:|
| `Classic Wah Clav` | -5.0 / -3.6 / -1.1 | 17.5 / 8.6 / 6.5 | -4.6 | 2.8 |
| `Stereo Wah Clav` | -8.6 / -3.1 / -3.4 | 8.4 / 9.6 / 6.8 | -10.3 | 5.9 |
| `Wah EP Ondre J` | -11.4 / -0.9 / +3.0 | 11.3 / 2.2 / 5.5 | -0.4 | 1.9 |
| `Snappy D6` | +0.2 / -3.6 / -3.4 | 6.0 / 6.2 / 6.2 | -10.3 | 5.9 |
| `Bounce Clav` | -5.0 / +0.5 / +0.3 | 7.9 / 2.5 / 4.0 | +1.8 | 3.6 |
| `24 Frames J3` | +4.8 / -1.2 / +0.4 | 3.0 / 3.6 / 3.6 | -0.7 | 5.2 |
| `Fan Club Piano` | +6.1 / +0.1 / +1.5 | 1.5 / 1.7 / 2.8 | +1.2 | 0.7 |
| `LoFi Piano` | +8.2 / +3.5 / +5.2 | 2.5 / 1.9 / 2.0 | +0.5 | 1.0 |
| `Distorted Whl II` | +5.9 / +2.9 / +4.1 | 4.8 / 4.1 / 3.3 | +3.1 | 3.9 |
| `Clav LFO Wah Whl` (linear wah) | -2.4 / -2.4 / -0.9 | 3.9 / 3.9 / 3.9 | -1.7 | 3.2 |
| `Astoria Grand` (reverb only) | -0.1 / -0.1 / +6.9 | 1.0 / 1.0 / 2.2 | +0.1 | 0.7 |

### 3.2 Oracle at the firmware rate, post stage bypassed (source matched)

| Program | Level default / front | Colour default / front | Dry level | Dry colour |
|---|---|---|---:|---:|
| `Classic Wah Clav` | -1.5 / -0.2 | 9.4 / 3.6 | +1.2 | 0.8 |
| `Stereo Wah Clav` | -5.6 / -0.1 | 7.6 / 1.4 | +0.1 | 0.8 |
| `Wah EP Ondre J` | -11.1 / -0.6 | 10.2 / 9.9 | +1.8 | 2.1 |
| `Snappy D6` | +3.7 / -0.2 | 1.7 / 1.6 | +0.1 | 0.8 |
| `Bounce Clav` | -4.4 / +1.1 | 7.6 / 2.7 | +3.2 | 2.7 |
| `24 Frames J3` | +4.9 / -1.2 | 1.5 / 2.1 | -0.9 | 4.3 |
| `Fan Club Piano` | +6.0 / 0.0 | 1.8 / 1.9 | +1.1 | 0.7 |
| `LoFi Piano` | +8.1 / +3.5 | 2.4 / 2.0 | +0.4 | 0.4 |
| `Distorted Whl II` | +5.9 / +2.9 | 5.0 / 4.2 | +2.9 | 4.1 |
| `Clav LFO Wah Whl` (linear wah) | -0.7 / -0.7 | 1.4 / 1.4 | 0.0 | 0.0 |

### 3.3 Oracle at half rate, bypassed (what D1621 saw)

| Program | Level default / front | Colour default / front | D1621 colour before / after |
|---|---|---|---|
| `Classic Wah Clav` | -5.1 / -3.7 | 3.1 / 15.6 | 4.1 / 15.4 |
| `Stereo Wah Clav` | -6.5 / -1.0 | 4.7 / 8.4 | 7.0 / 10.0 |
| `Wah EP Ondre J` | -8.5 / +2.0 | 8.2 / 12.1 | 8.1 / 11.9 |
| `Clav LFO Wah Whl` | -1.5 / -1.5 | 9.6 / 9.6 | not run |

The native engine at D1621's merge (`ae2bd8cb`) gives the same wah numbers as today's against the two firmware rate oracles, so the change is on the oracle side.

## Implications

- D1621's open question is closed. The default stays unchanged (owner's call).
- D1621's amp and compressor table was also measured at half rate. At the firmware rate `LoFi Piano` (+3.5) and `Distorted Whl II` (+2.9) are no longer within 1.6 dB.
- [D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md) is **not met** for making `--piano-fx1-front` the default:

| Condition | State |
|---|---|
| 1. Algorithm and mapping `VERIFIED` | No: the placement is tagged EMPIRICAL |
| 2. Committed LLE check | Partly: census and `lle_wah_probe.py`; the native side of s2 has none |
| 3. Legacy opt-out | `--legacy-piano-fx1` removes the word; the D1486 placement would need its own switch after a flip |
| 4. `render_hash`, 384 program sweep, 17 clip guard | Not run |
| 5. Nothing worse without explanation and fix | No: on today's oracle (3.1) colour gets worse on `Stereo Wah Clav` (8.4 to 9.6), `24 Frames J3` (3.0 to 3.6), `Fan Club Piano` (1.5 to 1.7) and `Snappy D6` (6.0 to 6.2), and the `Snappy D6` level gap grows (+0.2 to -3.6). `Stereo Wah Clav` and `Snappy D6` have a 10 dB dry gap (rocker filter, OQ95): explained, not fixed. `24 Frames J3` and `Fan Club Piano` are not traced |

- Colour numbers of wah programs from half rate runs ([wah-colour-gap](wah-colour-gap.md)) do not hold at the firmware rate.

## Follow-ups

1. OQ95: the Clavinet rocker row, the source gap of 3.2 and 3.3.
2. The level gaps left on `LoFi Piano` and `Distorted Whl II`.
3. The `Wah EP Ondre J` colour gap with the filter bypassed (9.9 dB; 2.2 with it on).

## Reproduce

`LIST` holds one backup entry per line for the eleven programs; `DIR` is the image directory.

```bash
cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK --only-file LIST
uv run python tools/lle_wah_probe.py --work W --lle-dir DIR \
    Bank_A__Classic_Wah_Clav Bank_A__Stereo_Wah_Clav Bank_E__Wah_EP_Ondre_J
# native with a switch, against the same oracle renders
target/release/lle_census_native BK F --ticks 14000 --event 1500:on:60:100 --event 9500:off:60 \
    --only-file LIST --piano-fx1-front
ln -s "$PWD/W/lle" F/lle && cp W/oracle.stamp F/
uv run python tools/lle_census_metrics.py measure --work F --out front.csv
```

Half rate oracle: the same census with `NS4_LLE_FX_FW_RATE=0 NS4_LLE_PRU_DELAY=0` in a new work directory. Bypass: `NS4_LLE_IIR_ACCEL=0` and, per oracle run, `--dsp-message 1000:1:4:W:0x3F800000` for the gate words `0x9403E`, `0x94042`, `0x94046`, `0x9404A` (`run_oracle(..., extra=...)`).
