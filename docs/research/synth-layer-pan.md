# Synth layer pan: the firmware pans each layer, the engine did not

- Checked date: 2026-12-23, OS v1.66.
- Sources (local, never committed): OS 1.66 images, factory bank, `tools/synth_layer_pan_probe.py`, `tools/lle_full_census.py`, `lle_census_native`. Pinned by digest in `synth/layer_pan.rs` (the ARM words of `kLayerPanSynA`, [synth-knob-laws](synth-knob-laws.md)). Committed: the census widths of [native-vs-lle-sweep-2026-12-23](native-vs-lle-sweep-2026-12-23.md).
- Question: why is the native synth mono on programs where the LLE is wide (census rank 3, "unison width")?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Result

| Item | Finding | Tag |
|---|---|---|
| Field | 7 bits per layer (`.ns4p` file bit 3111, then every 31 bits), two's complement, -60 to 60, 0 is centre. The converter prints it as `raw / 127` | VERIFIED (run, s2) |
| Law | `left = (1 - x)(1 + x / 3)`, `right = (1 + x)(1 - x / 3)`, `x = pan / 60`: the ARM words `DM(0xC1390 / 0xC1391)` at all 120 positions | VERIFIED (test `the_gains_equal_the_captured_arm_words`, LLE run s2) |
| Engine before | The pan was decoded and ignored | VERIFIED (code) |
| Port | `--synth-layer-pan`, default off then (on since section 4). Gains on the layer voice sum, ahead of its effects | VERIFIED (placement, s5) |

This corrects finding 3 of [lle-synth-layer-gain-path](lle-synth-layer-gain-path.md) ("there is no layer pan"). That run edited the `pan` key of the JSON, which `ns4 convert` does not write back into a program, so the two files were identical and nothing was tested.

## 2. LLE output against the field

A one-layer PURE saw program, effects off, level over the render:

| Field | Position | Left dB | Right dB |
|---:|---:|---:|---:|
| 0 | 0 | -39.71 | -39.71 |
| 4 | +4 | -40.11 | -39.34 |
| 32 | +32 | -44.90 | -37.69 |
| 96 | -32 | -37.69 | -44.90 |
| 124 | -4 | -39.34 | -40.11 |

At +32 the law gives 0.5496 (-5.20 dB) and 1.2607 (+2.01 dB); the run reads -5.19 and +2.02 dB.

```bash
cargo build --release -p nord-core --bin ns4
cargo build --release -p nord-tools --bin lle_engine_run
# PROGRAM.ns4p with every effect off (the tool refuses one with an effect on)
uv run --with numpy --with scipy python tools/synth_layer_pan_probe.py PROGRAM.ns4p --lle-dir DIR --work W --raw 0,4,32,96,124
```

## 3. Width against the LLE

Side over mid in dB, effects on, held C4; LLE values from the census. 191 programs with a synth layer; `gap` is `|native - LLE|`, `excess` the census measure `sum(max(gap / 10 - 1, 0))`. EMPIRICAL (one run).

| Set | Native flags | Median gap | Over 10 dB | Excess |
|---|---|---:|---:|---:|
| All 191 | default | 5.8 | 58 | 43.8 |
| All 191 | unison switches | 2.9 | 37 | 25.2 |
| All 191 | unison switches and `--synth-layer-pan` | 2.8 | 33 | 19.9 |
| 22 with a pan | default | 6.6 | 6 | 5.8 |
| 22 with a pan | unison switches | 1.9 | 4 | 5.4 |
| 22 with a pan | unison switches and `--synth-layer-pan` | 1.4 | 0 | 0.0 |

Unison switches: `--synth-stage-unison --synth-unison-weights --synth-unison-sync`, with `NS4_WAVE_TABLES` set. A pan counts when any of the three fields of the program is not 0. Examples: `PWM Pan Pad` (-60, +60) reads -30 dB (mono) without the flag, 0.7 dB with it, LLE 0.8; `Newschool Old J3` -30, -1.5, LLE -0.2.

## 4. Default (2026-12-28)

The 39 factory programs with a non-zero pan field, native on `main` against native with the pan, both against the same LLE renders (`tools/lle_full_census.py`, `lle_census_metrics.py measure`; no `NS4_WAVE_TABLES`). Stereo width gap in dB, native minus LLE. Per program: [data/synth-layer-pan-default.csv](data/synth-layer-pan-default.csv). `EMPIRICAL` (one run).

| Render | Median gap, before / after | Over 10 dB | Moved over 0.5 dB: closer / further |
|---|---:|---:|---:|
| effects off | 6.1 / 1.8 | 14 / 4 | 19 / 3 |
| effects on | 2.5 / 1.6 | 4 / 3 | 12 / 5 |

`PWM Pan Pad` goes from -28.9 to -0.1 dB, `Newschool Old J3` from -29.8 to -1.6. The pan is on by default, `--legacy-synth-layer-pan` turns it off. The placement ahead of the layer effects is verified in section 5.

### 4.1 The programs whose width gap grew

`Vibra Band`, `Cute Orchestra`, `Intense Score`, `Sunrise Mello`, `Brass and Wind` and `Vibra Spin Whl` are all `Sample` mode layers. Left / right balance (effects off, the effects-on render where there is no dry one; columns `balance_db_*` of [data/synth-layer-pan-default.csv](data/synth-layer-pan-default.csv)) against the LLE, all 39 programs: median error 0.98 dB before and 0.56 dB after, over 3 dB 7 before and 3 after, 13 closer and 4 further (error moved over 0.5 dB). `Sunrise Mello` and `Vibra Spin Whl` end closer in width or balance with effects off; `Sunrise Mello`'s change is effects-on only.

Five of the programs were split by layer: each layer's pan was set to +32 and to -32 with the others at 0, which gives that layer's left and right power ([data/synth-layer-pan-layers.csv](data/synth-layer-pan-layers.csv), `EMPIRICAL`). Where the two signs agree on the LLE, the pan law holds on sample layers. What differs is what each layer brings to the mix:

| Program | Layer split, LLE against native |
|---|---|
| `Cute Orchestra` | layer C holds 6 % of the power on the LLE and 54 % natively |
| `Brass and Wind` | shares differ (C: 26 % against 42 %) and layer B leans 0.8 dB left on the LLE, 5.1 dB natively |
| `Sunrise Mello` | A / B 16 / 84 % against 28 / 72 % |
| `Intense Score` | shares within 1.3 dB; each layer's own balance differs by 1.5 to 2.3 dB |
| `Vibra Band` | layer A about 11 % against 3 %. Layer C reads negative on both sides: the layers are not independent, so this split is only partly readable |

`Vibra Spin Whl` has one sample layer and was not split. The pan moves these mixes to the sides, so the differences show as balance or width. They predate the pan and are bean `ns4-slvl`; that the pan itself is not at fault is measured for the five above and inferred for `Vibra Spin Whl`.

### 4.2 The programs the pan moves away from the LLE (2026-12-30)

6 programs move away with effects off and 10 with effects on. Three programs were rendered one layer at a time, the other layers at level 0 (`ns4 convert --to-json`, `level`, `--to-ns4p`; the LLE as in `lle_full_census.run_oracle`, native `ns4 render-patch`; note 60, velocity 100; [data/synth-layer-pan-solo.csv](data/synth-layer-pan-solo.csv), one run). Effects off:

| Program | Balance gap per layer | Width gap per layer | Native minus LLE level, layers A / B / C |
|---|---|---|---|
| `Cute Orchestra` | 0.1 dB or less | 0.1 dB or less | 1.3 / 3.1 / 12.4 dB |
| `Brass and Wind` | 0.2 dB or less | 0.1 dB or less | 1.4 / 1.0 / 3.9 dB |
| `Vibra Band` | 0.5 / 0.1 / 0.9 dB | 1.3 / 0.3 / 2.5 dB | 1.8 / 2.7 / 2.3 dB |

So the levels of the layers against each other differ by up to 11 dB (`Cute Orchestra`, C against A). Layers A and C of `Vibra Band` also differ in image on their own, which the levels do not explain.

The `Brass and Wind` layer B lean of s4.1 (0.8 dB on the LLE, 5.1 dB natively) does not show when the layer plays alone (-5.6 and -5.7 dB). s4.1 estimates each layer from renders of the whole mix and assumes the layers add in power; the render alone is the direct measurement and supersedes it. The LLE sets that level from the gains of the sample map, the engine from the stroke gain (`sample-map-gain.md`, opt-in there, not on this branch). The same programs with the map gains, `EMPIRICAL` ([data/synth-layer-pan-levels.csv](data/synth-layer-pan-levels.csv)):

| Programs | Width gap, effects off, without / with the pan under map gains | Reading |
|---|---|---|
| `Cute Orchestra` | -3.5 / 0.6 (stroke gains: -0.4 / 2.4) | explained by the sample levels |
| `Hybrid Str Whl` | -5.1 / -3.9 (stroke: -9.3 / -9.4) | explained by the sample levels |
| `Vibra Band` | 2.2 / 5.1 (stroke: 1.2 / 3.2) | not explained |
| `Intense Score` | 0.2 / 1.3 | not explained |
| `Brass and Wind` | 1.4 / 1.9 | not explained |

Over the 39 programs, the left / right balance error also grows on `FM Cloud Whl` (0.68 to 1.61 dB, no sample layer) and `Rudiments` (0.88 to 1.55 dB); neither is explained.

With effects on, `Sunrise Mello` (0.1 / -0.8), `Vibra Band`, `Intense Score` and `Brass and Wind` stay apart. The other wet programs (`Mirror Image Pad`, `FM Cloud Whl`, `Calling Whl`, `Gradient Whl`, `Vibra Spin Whl`, `Hybrid Str Whl`) move by 0.7 dB or less, or closer under map gains; `Mirror Image Pad` and `FM Cloud Whl` have no sample layer.

## 5. Where the gains act (2026-12-30)

Every layer effect runs on the FX chips. `tools/synth_layer_pan_place.py` holds 44 notes, so all three synth voice cores play, and samples the voice words each core puts into its FX core 1 receive block ([lle-fx-routing](lle-fx-routing.md) s1), every layer pan centred and then hard right. `PWM Pan Pad`, one run each, `VERIFIED`:

| Voice core | Centred, left / right peak | Hard right, left / right peak |
|---|---|---|
| ORG core 1 | 1.410753 / 1.410753 | 0.000000 / 1.880978 |
| ORG core 2 | 1.012878 / 1.012878 | 0.000000 / 1.350486 |
| PNO core 2 | 1.547273 / 1.547273 | 0.000000 / 2.063000 |

The left words are silent when they arrive and the right ones are 4 / 3 of the centred ones, the law at +60. Each voice core loads `DM(0xC1390 / 0xC1391)` at one instruction. So the pan acts before the first effect of a layer. At the output, the reverb of a hard-right program still reaches the left side.

```bash
cargo build --release -p nord-tools --bin lle_engine_run
uv run --with numpy python tools/synth_layer_pan_place.py PROGRAM.ns4p --lle-dir DIR --work W
```

## Not covered

- Arp pattern pan (`Moving Chords`, `Synth Engine`): a separate path ([arp-pan-lanes](arp-pan-lanes.md)). Native pans the steps too; the census note is 0.6 s, one or two steps, and which step sounds first depends on the clock position and KB Sync (D1382), so their width gap is not evidence of a missing stage (EMPIRICAL).
- FM unison: with the existing `--synth-fw-fm` the effects-off width reads -11.8 dB on `Rich FM Pad Whl` (LLE -10.2) and -21.4 dB on `Melody Pad` (LLE -20.1), where the default is mono. `--synth-fm-unison` (copies of the placeholder voice) read +2.5 and -7.4, too wide (EMPIRICAL). Fixed by starting the copies in phase ([synth-fm-unison](synth-fm-unison.md), "Start phases").
- Organ and piano layer pan.

## Implications

- `--synth-layer-pan` is a default candidate: it follows a VERIFIED law and removes every over-limit width gap of the panned programs.

## Follow-ups

- SUPER stage unison is wider than the LLE on some programs (`Super Org Punch` -5.5 against -22.5, `Lush Pluck Whl` -14.3 against -21.7, `Shoreline Whl` -8.6 against -25.2, effects off): the channel allocation and phases of [synth-stage-unison](synth-stage-unison.md) "Not covered".
