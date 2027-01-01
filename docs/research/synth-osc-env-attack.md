# The osc envelope attack is a straight line on the full machine

- **Checked:** 2026-12-29, OS v1.66, release build, `NS4_WAVE_TABLES` set.
- **Sources (local, never committed):** the factory bank, `lle_engine_run` (ARM and SHARC images, `--probe` on PNO core 2 `DM(0xC118E)`, the level of the layer A osc envelope chain), `tools/synth_osc_env_attack.py`. Data: [synth-osc-env-attack.csv](data/synth-osc-env-attack.csv), [synth-shape-saw-osc-env.csv](data/synth-shape-saw-osc-env.csv), [synth-osc-env-attack-census.csv](data/synth-osc-env-attack-census.csv).
- **Question:** why does `--synth-fw-shape` move `Leaky Stabs II` 6 dB away from the LLE (bean `ns4-sawl`)?

## 1. Cause

`Leaky Stabs II` has Osc Env Amount +1.0 on Osc Ctrl (attack 31 ms, decay 132 ms). The Shape saw stage reads Osc Ctrl, so the envelope moves its second saw: at 1 the pair is the saw an octave up, 6 dB quieter. The plain saw of the default never reads Osc Ctrl.

The native attack was an exponential approach with the displayed time as its constant, finished at 0.999: about 7 times the displayed time (214 ms). The level sat near 1 for most of a stab. Switching Osc Ctrl off for the stage alone restores the default's numbers; removing its Unison lanes changes nothing.

## 2. The firmware law

Level read at 25, 50 and 75 % of the displayed attack after the note on (`VERIFIED`, one run per point):

| Program | Attack ms | LLE | Straight line | Native default |
|---|---:|---|---|---|
| Widthh | 0.5 | 1.000 / 1.000 / 1.000 | 0.250 / 0.500 / 0.750 | 0.221 / 0.394 / 0.528 |
| Cinema Rise (Env To Pitch) | 2.5 | 0.201 / 0.457 / 0.713 | 0.250 / 0.500 / 0.750 | 0.221 / 0.394 / 0.528 |
| Big Analog Pluck (Env velocity) | 14 | 0.236 / 0.478 / 0.720 | 0.250 / 0.500 / 0.750 | 0.221 / 0.394 / 0.528 |
| Leaky Stabs II | 31 | 0.250 / 0.504 / 0.757 | 0.250 / 0.500 / 0.750 | 0.221 / 0.394 / 0.528 |
| Syn Flute | 54 | 0.247 / 0.496 / 0.744 | 0.250 / 0.500 / 0.750 | 0.221 / 0.394 / 0.528 |

The line fits within 0.05 from 2.5 ms up; the shortfall at short times is a constant latency of about 0.12 ms. At 0.5 ms (the lowest knob step) the chain is full within 3 ticks, faster than the displayed time: the port ramps over 0.5 ms (`ASSUMED`, not audible).

## 3. Effect on the SHAPE saw programs

Gaps to the LLE, effects on, native minus oracle in dB with a fixed 10 dB level anchor, note 60 ([synth-shape-saw-osc-env.csv](data/synth-shape-saw-osc-env.csv), `EMPIRICAL`):

| Program | Default level / colour | `--synth-fw-shape` | plus `--synth-osc-env-linear-attack` |
|---|---:|---:|---:|
| Leaky Stabs II | -0.9 / 3.0 | -7.1 / 8.1 | -1.5 / 2.9 |
| Forever Split | 1.0 / 5.3 | -1.9 / 1.6 | -1.9 / 1.6 |
| Hybrid Strings 2 | -0.2 / 2.8 | -1.9 / 2.3 | -1.9 / 2.3 |
| Big Analog Pluck | 5.8 / 2.8 | 5.5 / 2.9 | 5.5 / 2.8 |
| Calling Whl | -2.6 / 1.8 | -2.8 / 2.2 | -2.8 / 2.2 |

The linear attack alone leaves these five as they are (`Big Analog Pluck` has too small an amount to show).

## 4. Same pattern elsewhere

| Envelope | Attack shape | Verdict |
|---|---|---|
| Amp and filter envelope, strip chain (default) | linear record `y += b` (`fw_adr_chain.rs`) | already linear |
| Filter envelope, classic chain (`--legacy-all`) | exponential, finished at 0.999 | legacy path, left as it is |
| Osc envelope: Osc Ctrl, Env To Pitch, FM depth, WAVE position | one shared level `v.oenv` | all fixed by the switch |

## Reproduce

```bash
W=/path/outside/the/repository  # holds vendor audio and programs: never inside the checkout
export NS4_WAVE_TABLES=OS-UPDATE-FILE NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1
uv run python tools/synth_osc_env_attack.py --work "$W" --lle-dir DIR --out docs/research/data/synth-osc-env-attack.csv \
  --program Bank_E__Widthh:0.5 --program Bank_E__Cinema_Rise:2.5 --program Bank_D__Big_Analog_Pluck:14 \
  --program Bank_A__Leaky_Stabs_II:31 --program Bank_C__Syn_Flute:54
uv run python tools/synth_shape_saw_gaps.py --work "$W" --backup BK.ns4b --out docs/research/data/synth-shape-saw-osc-env.csv
uv run python tools/lle_census_variants.py --work "$W" --backup BK.ns4b --only synth-osc-env-linear-attack \
  --out docs/research/data/synth-osc-env-attack-census.csv
```

## 5. Remeasured on `main` of 2027-01-01

The 14 factory programs that either switch changes, against the LLE, `NS4_WAVE_TABLES` set, note 60, velocity 100 ([data/synth-shape-saw-remeasure.csv](data/synth-shape-saw-remeasure.csv), `EMPIRICAL`, one run). Level is native minus LLE; the reference is 9.1 dB, the median `dry_level` of the 115 synth-only rows of the committed full census, [data/native-vs-lle-full-sound.csv](data/native-vs-lle-full-sound.csv). Colour gaps in dB, effects off.

| Switch | Closer | Further |
|---|---|---|
| `--synth-osc-env-linear-attack` | colour: `Syn Flute` 12.2 to 0.2, `Lyle Lead J3` 3.1 to 0.5, `Coral Whl` 3.2 to 0.6, `Synth Clarinet` 1.8 to 0.1, `Moving Chords` 2.8 to 2.2 | colour: `FM Harpies` 9.3 to 10.6 (effects on 7.0 to 8.4) |
| plus `--synth-fw-shape` | colour: `Forever Split` 6.4 to 2.0, `Calling Whl` 3.0 to 2.4 | level: `Hybrid Strings 2` 0.0 to 1.2 dB from the reference, `Leaky Stabs II` 0.1 to 0.7; colour with effects on: `Calling Whl` 1.9 to 2.4; tail: `Hybrid Strings 2` 0.1 to 1.5 |

Both stay opt-in (D2026 condition 5). `FM Harpies` is not explained: its probed envelope chain is full 11 ticks after the key (`1.8 ms` displayed, [data/synth-osc-env-attack-fm-harpies.csv](data/synth-osc-env-attack-fm-harpies.csv)), which neither the straight line nor the exponential gives, and its layers are FM. `Leaky Stabs II` is also a D22 guard clip, which was not run.

```bash
export NS4_WAVE_TABLES=OS-UPDATE-FILE   # 14.txt: the programs of data/synth-shape-saw-remeasure.csv
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --only-file 14.txt
N="target/release/lle_census_native BK.ns4b"; E="--ticks 14000 --event 1500:on:60:100 --event 9500:off:60 --only-file 14.txt"
$N W2 $E --synth-osc-env-linear-attack                    # linear-attack
$N W3 $E --synth-osc-env-linear-attack --synth-fw-shape   # fw-shape+linear-attack
cp -r W/lle W/oracle.stamp W2/ && cp -r W/lle W/oracle.stamp W3/
for d in W W2 W3; do uv run python tools/lle_census_metrics.py measure --work $d --out $d/census.csv; done
uv run python tools/synth_osc_env_attack.py --work W --lle-dir DIR --out harpies.csv --program Bank_F__FM_Harpies:1.8
```

## Implications

- `--synth-osc-env-linear-attack` ports the law. It is opt-in: it moves default renders and the D22 hardware clips were not available to the run that wrote this note.
- With it, the reason `SHAPE` saw stayed opt-in ([D1987](../decisions/D1987-shape-saw-stays-opt-in.md)) is gone for `Leaky Stabs II`.

## Follow-ups

- Run the D22 clip guard with both switches, then decide both defaults.
