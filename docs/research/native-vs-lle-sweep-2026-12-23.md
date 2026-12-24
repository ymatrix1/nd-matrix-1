# Full-sound gaps against the LLE, ranked by cause

- **Checked:** 2026-12-23 (branch at `29dd53bf`, `main` merged up to `dd065813`), OS v1.66, release build, `NS4_WAVE_TABLES` set for every native render.
- **Oracle:** after the two fixes of 2026-12-23 that restored the dropped voice passes ([D1317](../decisions/D1317-sample-tail-filter-is-opt-in-and-the-voice-buses-run-at-half-rate.md)) and organ passes (#1327). Numbers from before them are not comparable.
- **Sources (local, never committed):** factory bank and OS v1.66 images, set up as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6. Data (numbers and program names only, D20, D128): [full census](data/native-vs-lle-full-sound-2026-12-23.csv), [ablation](data/native-vs-lle-ablation-2026-12-23.csv), [switches](data/native-vs-lle-switches-2026-12-23.csv), [same-input FX](data/fx-same-input-2026-12-23.csv).
- **Question:** which work closes the most audible difference between the native default and the LLE now, and how many programs does it reach?

Every number is **EMPIRICAL**: one deterministic run, one note (60, velocity 100, held 0.33 s). The oracle is not the instrument.

## Implications

- Synth first: the filter ports that already exist, then unison width. Effects and the piano source gain little now.
- `synth-unison-weights` and `synth-stage3` are the safest default candidates. The seven switches together gain the most but make 58 programs worse, so they need a per-switch check.
- The organ width number came from an oracle fault, fixed after this census (section 3).

## 1. Result

**371 of 384 programs compare; 344 are over at least one limit** (level 3 dB, colour 4 dB, tail 10 dB, width 10 dB). "Excess" is the sum over programs and metrics of `max(|gap| / limit - 1, 0)`. The default has 946 in total: synth programs 604, piano 329, sample 269, organ 71 (mixed programs count in each; synth or sample together 788).

| Rank | Work | Programs | Evidence | State |
|---:|---|---:|---|---|
| 1 | **Synth filter** (cutoff, type gain, envelope, drive) | 116 synth-only measured; 51 improve by over 2 dB colour with it off | Ablation: colour 7.2 to 3.7 dB, 39% of their excess | Opt-in ports exist, rank 2 |
| 2 | **Turn on the filter switches that gain** | 268 | `synth-combo-cutoff` (seven switches): 164 better, 58 worse, -187 excess (24% of the synth and sample excess). Without `fw-cutoff`: 151, 66, -140. Alone: `fw-cutoff` -65, `filter-gain` -55, `stage3` -49, `filter-drive` -33 | Section 5 |
| 3 | **Synth unison width** | 71 synth-only with unison | Ablation: width gap 14.2 to 0.0 dB, level 5.9 to 3.6 dB, 24% of excess. 45 are over the width limit, 7 without unison | No switch fixes width: new work |
| 4 | **`unison-weights`** | 24 | 23 better, 1 worse, -19, level | Ready |
| 5 | **Synth level and the rest of the synth** | 115 synth-only: 76 over the level limit, 95 over colour | With the filter off the median colour is 3.7 dB, inside the limit | `fw-lfo-gen` -21, `fw-osc-ctrl` -13, `fw-shape` -10, `arp-step-law` -9 |
| 6 | **Sample tail filter** (`--sample-deemphasis`) | 22 plain sample programs it moves | Plain: colour 5.2 to 3.1 dB (8 better, 6 worse). Flagged: 3 better, 41 worse (oracle limit) | Needs the D22 guard |
| 7 | **Organ B3 options** (`b3-processor` with `b3-scanner`) | 20 | 14 better, 3 worse, -10 | Ready to review |
| 8 | **Organ width** | 19 of 23 organ-only over the limit | Effects-off width gap 18 dB, from the **oracle** side (section 3) | Oracle fixed after the census; no native work needed for it |
| 9 | **FX chain, same input** | 156 one-source programs, 57 over a limit | 99 within, median colour 1.9 dB; piano is the weakest (29 of 62 within, 3.5 dB) | Small |
| 10 | **Piano source** | 79 piano-only | Effects-off colour 2.4 dB | Nothing urgent |

Synth LFO, vibrato and envelope amounts are **not** a cause on this note: their ablation removes none of the excess (-2%).

Not ranked because this oracle cannot judge them: EQ, modulation and delay (the FX core units run at half rate, [fx-same-input](fx-same-input.md) s6), sample programs with a layer octave or a stand-in sample, the master bus.

## 2. Census by group

| Group | Programs | Level dB | Colour dB | Tail dB | Width dB |
|---|---:|---:|---:|---:|---:|
| sources: synth | 106 | -1.2 | 7.5 | -1.0 | -0.9 |
| sources: piano | 67 | -1.1 | 3.9 | -10.4 | -0.1 |
| sources: piano+synth | 41 | +1.5 | 8.2 | -0.9 | -3.2 |
| oracle limit: sample octave | 39 | -1.2 | 14.0 | -2.0 | -0.2 |
| sources: sample | 23 | -2.8 | 8.9 | -3.1 | -0.1 |
| effects | 21 | -0.2 | 5.0 | -6.1 | 0.0 |
| sources: organ | 20 | +1.6 | 7.4 | +3.0 | +18.1 |
| within limits | 19 | +0.4 | 2.5 | -1.7 | 0.0 |
| other engine mixes (sources) | 35 | | | | |
| silent or failed | 13 | | | | |

Medians of the effects-on gaps, native minus oracle. Full tables: `tools/lle_census_metrics.py report --csv docs/research/data/native-vs-lle-full-sound-2026-12-23.csv`.

## 3. What the oracle fixes changed

Effects-off median colour, programs with one engine:

| Engine | Programs | 2026-12-22 dB | Now dB |
|---|---:|---:|---:|
| synth | 115 | 10.8 | 7.2 |
| organ | 23 | 10.6 | 6.6 |
| sample | 56 | 10.4 | 9.1 |
| piano | 79 | 2.4 | 2.4 |

**Organ width (not attributed).** The native organ width did not move (-9.3 dB, side over mid, median of 23). The oracle's went from -12.4 to -24.5 dB, near mono, so the effects-off width gap went from 0.0 to 18.2 dB. These programs keep their rotary with effects off. Settled after this census: the fixed route lost the right channel of the stereo organ lane ([lle-fx-routing](lle-fx-routing.md) s9). With it restored, the organ-only B3 width gap is about 2 dB ([organ-dry-gap-by-model](organ-dry-gap-by-model.md)). The organ rows of this census, its width column above all, predate that fix.

**Sample.** The 39 programs with a layer octave stay an oracle limit (**ASSUMED**: the stand-in feed still sends the zone of note 60, [sy-pitch-sport3](sy-pitch-sport3.md) s8).

## 4. Ablation: one synth sub-system off on both sides

116 synth-only programs, effects off. Only programs the ablation changes run.

| Off on both sides | Programs | Colour dB | Width dB | Level dB | Excess removed |
|---|---:|---|---|---|---:|
| filter | 116 | 7.2 to 3.7 | 8.2 to 9.2 | 5.0 to 4.3 | 39% |
| unison | 71 | 7.7 to 8.0 | 14.2 to 0.0 | 5.9 to 3.6 | 24% |
| LFO, vibrato, env amounts | 113 | 6.9 to 7.2 | 8.3 to 8.1 | 4.8 to 5.0 | -2% |

Medians of the absolute gaps. The CSV's `native_moved` and `oracle_moved` columns say how far each side moves.

## 5. Opt-in switches, scored against the same oracle renders

Each switch alone, on the programs of its engine, effects on. Better or worse: the program's excess moves by over 0.1 (default total 946). Each run first gave the census audio back without a switch.

| Switch | Moved | Better | Worse | Excess change |
|---|---:|---:|---:|---:|
| `synth-combo-cutoff` | 268 | 164 | 58 | -187 |
| `synth-combo` | 267 | 151 | 66 | -140 |
| `synth-fw-cutoff` | 179 | 95 | 45 | -65 |
| `synth-filter-gain` | 208 | 112 | 58 | -55 |
| `synth-stage3` | 32 | 26 | 5 | -49 |
| `synth-filter-drive` | 267 | 117 | 58 | -33 |
| `synth-fw-lfo-gen` | 37 | 9 | 12 | -21 |
| `synth-unison-weights` | 24 | 23 | 1 | -19 |
| `synth-lfo-unipolar` | 21 | 8 | 8 | -18 |
| `piano-keyup-fw` | 68 | 34 | 0 | -17 |
| `synth-fw-osc-ctrl` | 63 | 26 | 24 | -13 |
| `organ-b3-combo` | 20 | 14 | 3 | -10 |
| `synth-fw-shape` | 10 | 8 | 2 | -10 |
| `synth-arp-step-law` | 21 | 12 | 7 | -9 |
| `synth-fw-env-law` | 91 | 38 | 31 | -7 |
| `synth-fw-filter` | 167 | 57 | 74 | -7 |
| `synth-knob-words` | 31 | 20 | 6 | -7 |
| `synth-settled-rates` | 204 | 35 | 23 | -5 |
| `program-performance` | 2 | 2 | 0 | -5 |
| `synth-pure-waves` | 6 | 3 | 0 | -2 |
| `piano-unison-fw` | 6 | 3 | 2 | -2 |
| `b3-processor` | 20 | 8 | 6 | -1 |
| `synth-stage-unison` | 81 | 28 | 38 | 1 |
| `firmware-piano-dyn-comp` | 29 | 5 | 10 | 1 |
| `firmware-piano-timbre` | 39 | 10 | 13 | 2 |
| `firmware-piano-bus` | 75 | 9 | 20 | 2 |
| `organ-farfisa` | 2 | 0 | 2 | 4 |
| `leslie-firmware` | 18 | 5 | 11 | 7 |
| `synth-fw-adr-law` | 223 | 45 | 63 | 7 |
| `synth-fw-fm` | 22 | 9 | 13 | 8 |
| `b3-bass-processor` | 19 | 4 | 14 | 10 |
| `sample-deemphasis` | 71 | 11 | 47 | 19 |
| `piano-slew-fw` | 79 | 20 | 55 | 45 |
| `firmware-all` | 27 | 4 | 20 | 65 |
| `organ-tone-firmware` | 27 | 4 | 20 | 65 |
| `piano-smp-ring` | 79 | 14 | 62 | 83 |
| `firmware-piano-chain` | 79 | 0 | 79 | 297 |

A negative excess change is a gain, a positive one a loss. Under 1 excess either way, or no program moved: `b3-percussion-envelope`, `b3-percussion-gain`, `b3-scanner`, `b3-tail`, `farfisa-processor`, `firmware-bend-law`, `firmware-master-stage`, `firmware-piano-string-res`, `firmware-swell-law`, `fx-defaults-firmware`, `organ-key-click`, `organ-level-firmware`, `piano-stream-edges`, `piano-type-gating`, `pipe2-wave`, `program-fx-global`, `sample-pitch-fw`, `synth-arp-accent-law`, `synth-arp-range-law`, `synth-fixed-osc-ctrl`, `synth-fm-unison`, `synth-glide-law`, `synth-mono-return-law`, `synth-noise-row-oracle`, `synth-octave-limit`, `synth-osc-ctrl-env-velocity`, `synth-sustain-pedal`, `synth-vibrato-law`, `vox-key-queue`, `vox-vibrato-program`.

`synth-combo` is `stage3`, `filter-gain`, `unison-weights`, `filter-drive`, `fw-env-law` and `knob-words` together; `synth-combo-cutoff` adds `fw-cutoff`. `organ-b3-combo` is `b3-processor` with `b3-scanner`.

## 6. Limits

- One short note. Release, velocity, pedal, controllers and slow modulation are not covered.
- The limits and the excess score are a triage rule (**ASSUMED**), not a listening test.
- Switch gains are against the oracle only. A default flip also needs the guards of D22 and the owner.
- `filter-gain` uses constants fitted from an oracle (D195), so its gain is partly circular.
- FX unit switches (`--fx-*`) were not run: the oracle cannot judge them.
- `synth-wave-bank` has no row: with the OS update file the bank is already on by default.
- Ablation measures what leaves with a sub-system, including its interaction with the others. The shares do not add to 100%.
- A native render of the synth programs needs about 14 GB of RAM with 4 jobs; use `--jobs 2` or `3`.

## 7. Reproduce

Set up `DIR`, `BK` and the work directory `W` as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6. Start with a new, empty `W` (a directory is tied to the oracle that rendered it). Run `export NS4_WAVE_TABLES=/path/to/OS-CONTAINER` (the OS v1.66 container) before the first command and keep it for all of them: the ablation and switch tools stop when the engine no longer gives the census audio back.

```bash
cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run --bin fx_same_input
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK --jobs 3        # 764 runs, about 2 h on 4 cores
uv run python tools/lle_census_metrics.py measure --work W --out full.csv
uv run python tools/lle_census_ablate.py --work W --lle-dir DIR --backup BK --out abl.csv      # about 1 h
uv run python tools/lle_census_variants.py --work W --backup BK --out sw.csv --jobs 3          # about 4 h; --only NAME for one
uv run python tools/lle_fx_same_input.py --work W --out-dir O --exe target/release/fx_same_input --csv fx.csv
```

## Follow-ups

- Find why native unison gives no width (bean `ns4-fsy1`).
- Check the programs the combined switches make worse, switch by switch.
- Feed each sample layer its own zone in the oracle, then rank the 39 flagged programs (bean `ns4-fsm1`).
