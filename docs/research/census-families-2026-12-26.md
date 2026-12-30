# Full-sound census by filter type and oscillator family, 2026-12-26

- **Checked:** 2026-12-26, OS v1.66, release build. Native renders on `main` @ `924d694c`; oracle renders built at `02bccf3c` (no oracle crate changed in between).
- **Sources (local, never committed):** the factory bank and OS update named in `AGENTS.md`; `tools/lle_full_census.py`, `tools/lle_census_metrics.py`, `tools/lle_census_families.py`. Method, limits and oracle caveats: [native-vs-lle-full-sound](native-vs-lle-full-sound.md) sections 2 and 3.
- **Oracle settings:** `NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`. No `--mixed-piano`, no `NS4_LLE_TO_ROTARY`, no `NS4_LLE_PRU_DELAY`. `NS4_WAVE_TABLES` was **not** set for the native side (sections 1 to 5); section 6 sets it.
- **Related:** [census-2026-12-26.csv](data/census-2026-12-26.csv) and [audio-remaining](audio-remaining.md) (#1646) are a separate census of the same day with `NS4_LLE_TO_ROTARY=1` and `--piano-post-stage`, with the large gaps attributed to core switches. Its counts differ from these because its settings do. Use it for switch attribution.
- **Question:** where does the native default differ most from the LLE now, per program, filter type and oscillator family?

Data (numbers and program names only): [census-fwroute-2026-12-26.csv](data/census-fwroute-2026-12-26.csv) (ranked), [census-fwroute-2026-12-26-families.csv](data/census-fwroute-2026-12-26-families.csv) (same order, with filter type and family), [census-fwroute-2026-12-26-synth-cab.csv](data/census-fwroute-2026-12-26-synth-cab.csv) (section 6). Every number is **EMPIRICAL**: one run per program, note 60.

## 1. Short answer

1. 764 oracle runs, none failed. 374 of 384 programs compare (5 silent only in the oracle, 5 silent on both sides).
2. 87 programs are at score 1 or under (51 on 2026-12-24), 8 at 6 or over (12).
3. Synth with a filter on is still the largest group: LP12 57 of 63 programs over a limit, Ladder24 20 of 22, LP24 36 of 46. With the filter off, 24 of 54.
4. The native piano level is 7.1 dB lower than on 2026-12-24 and the oracle's is unchanged ([D1486](../decisions/D1486-piano-and-organ-level-as-the-firmware-sets-them.md)). The piano median gap is now 0.8 dB (9.4 before). Tools that hardcode 8.5 dB are stale.
5. `--fx-synth-cab` (opt-in) changes 7 programs, all with a synth amp: 6 better, 1 worse (section 6). It needs `NS4_WAVE_TABLES`, which by itself changes 44 programs.

## 2. Scores

| Score (1 = one limit) | 2026-12-24 (373 scored) | 2026-12-26 (374 scored) |
|---|---:|---:|
| 6 or more | 12 | 8 |
| 3 to under 6 | 76 | 65 |
| under 3 | 285 | 301 |
| of which 1 or under | 51 | 87 |
| median | 1.88 | 1.71 |

The runs differ in the native core and in the oracle settings, so a change cannot be put on one of them. Median level gap of the effects-off render (native minus oracle): firmware routing 10.1 dB, piano bus tap 0.8 dB.

## 3. Worst programs

| Rank | Score | Program | Engines | Furthest metric | Level dB | Colour dB | Effects-off level / colour dB |
|---:|---:|---|---|---|---:|---:|---|
| 1 | 14.1 | Bank D / Dramatic Opening | synth | level | -42.3 | 24.6 | -44.4 / 24.0 |
| 2 | 11.0 | Bank D / Glow Chords Whl | synth | level | -33.0 | 20.9 | -33.6 / 19.3 |
| 3 | 9.0 | Bank F / Synth Clarinet | synth | colour | 5.4 | 35.9 | 6.5 / 37.5 |
| 4 | 8.0 | Bank C / TapePiano AT | piano+synth | level | -20.2 | 32.0 | -34.6 / 30.9 |
| 5 | 6.8 | Bank E / Short Chords | synth | level | -20.3 | 7.9 | -19.7 / 8.6 |
| 6 | 6.8 | Bank B / Clav LFO Wah Whl | piano | tail | -2.6 | 9.9 | -1.0 / 0.3 |
| 7 | 6.5 | Bank D / Danceflr Peak MW | synth | level | -19.4 | 2.3 | -19.7 / 2.3 |
| 8 | 6.1 | Bank F / Unclocked Pad | synth+sample | level | 18.2 | 15.5 | 15.7 / 16.9 |
| 9 | 5.8 | Bank D / Super Org Punch | synth | colour | -2.5 | 23.4 | -2.2 / 25.1 |
| 10 | 5.8 | Bank F / ZigZag Arp J3 | synth | level | -17.5 | 5.6 | -17.7 / 7.7 |
| 11 | 5.8 | Bank E / Flammable AT | synth | colour | 4.4 | 23.2 | 4.2 / 20.7 |
| 12 | 5.6 | Bank F / Time Warp Saw | synth | level | -16.9 | 18.9 | -13.0 / 13.6 |
| 13 | 5.5 | Bank A / Tines Layer | piano+synth | colour | 5.4 | 21.9 | 7.7 / 26.6 |
| 14 | 5.1 | Bank F / ScissorSplit Whl | synth | level | -15.4 | 10.9 | -15.5 / 10.9 |
| 15 | 5.1 | Bank E / Church Layer 1 | organ+piano+synth | level | -15.3 | 9.9 | -15.6 / 9.8 |

## 4. By filter type

Programs with a synth layer. `mixed` means the layers differ. Gaps are medians, native minus oracle, effects on.

| Filter | Programs | Over a limit | Level dB | Colour dB | Below 9 kHz dB | Tail dB | Width dB |
|---|---:|---:|---:|---:|---:|---:|---:|
| mixed | 78 | 71 | 1.6 | 7.2 | 6.8 | 0.9 | -1.6 |
| LP12 | 63 | 57 | 0.6 | 5.5 | 5.3 | 0.8 | -0.8 |
| off | 54 | 24 | -0.9 | 2.3 | 2.1 | 0.0 | -0.2 |
| LP24 | 46 | 36 | 0.2 | 4.5 | 3.7 | 2.0 | -0.3 |
| Ladder24 | 22 | 20 | -3.1 | 5.5 | 5.3 | 1.9 | 0.6 |
| BandPass | 5 | 5 | 3.6 | 6.2 | 6.1 | 1.3 | 0.0 |
| HighPass | 4 | 3 | -2.5 | 3.0 | 2.7 | -1.3 | 1.3 |

The rows include programs with other engines, so they rank where to look and do not attribute a gap to the filter.

## 5. By oscillator family

Family is `mode/wave` as `lle_census_native` writes it. Families with fewer than 3 programs are left out.

| Family | Programs | Over a limit | Level dB | Colour dB | Below 9 kHz dB | Tail dB | Width dB |
|---|---:|---:|---:|---:|---:|---:|---:|
| mixed | 105 | 95 | 1.8 | 7.0 | 6.6 | 0.8 | -1.3 |
| Sample/1 | 39 | 20 | -1.6 | 3.2 | 3.2 | -0.2 | -1.5 |
| Analog/2 | 33 | 31 | -1.1 | 5.4 | 4.9 | 1.0 | 0.0 |
| Analog/1 | 19 | 16 | -0.3 | 5.3 | 4.4 | 1.9 | 4.9 |
| Analog/0 | 18 | 17 | -3.0 | 8.7 | 8.7 | 1.9 | -4.0 |
| Sample/2 | 18 | 7 | 0.3 | 2.1 | 2.0 | -0.6 | 0.6 |
| Sample/0 | 15 | 7 | -1.4 | 2.1 | 2.1 | 0.5 | -0.6 |
| Analog/3 | 6 | 6 | 0.5 | 4.4 | 4.4 | 1.3 | -5.5 |
| Analog/6 | 6 | 6 | 5.0 | 7.3 | 6.4 | 3.2 | 0.7 |
| Analog/4 | 4 | 4 | 5.6 | 3.9 | 3.3 | 1.8 | -0.4 |
| Analog/5 | 3 | 1 | -2.8 | 2.7 | 2.7 | -0.5 | -0.9 |

## 6. Opt-in: the synth units' amp cabinet

`--fx-synth-cab` reads its words from the OS update through `NS4_WAVE_TABLES`. That variable also turns on other file backed tables, so both native sides here had it set, against the same oracle renders. All three runs use the same binary.

| Native run | Data | Programs at 1 or under | 6 or more | Median score |
|---|---|---:|---:|---:|
| no variable (sections 1 to 5) | [census-fwroute-2026-12-26.csv](data/census-fwroute-2026-12-26.csv) | 87 | 8 | 1.71 |
| `NS4_WAVE_TABLES` | [census-fwroute-2026-12-26-wave-env.csv](data/census-fwroute-2026-12-26-wave-env.csv) | 89 | 8 | 1.65 |
| `NS4_WAVE_TABLES`, `--fx-synth-cab` | [census-fwroute-2026-12-26-synth-cab.csv](data/census-fwroute-2026-12-26-synth-cab.csv) | 92 | 9 | 1.62 |

The last two rows differ only by the switch. 7 programs change, all with a synth amp. Both use the median of the `NS4_WAVE_TABLES` run (9.8 dB on the firmware routing).

| Over the 7 changed programs | `NS4_WAVE_TABLES` | plus `--fx-synth-cab` |
|---|---:|---:|
| Median absolute level gap dB | 7.0 | 4.8 |
| Median colour gap dB | 3.5 | 3.2 |
| Within limits | 0 | 3 |
| Score better / worse by more than 0.05 | | 6 / 1 |

The one worsening is `Silent Upright` (5.2 to 7.1). The variable alone changes 44 programs (20 better, 6 worse by more than 0.05); it is not part of the cabinet's effect. The same-input test of the cabinet is in [fx-same-input](fx-same-input.md) section 7. The switch stays opt-in ([D1985](../decisions/D1985-synth-amp-cabinet-default.md)). `Silent Upright` worsens because the cabinet adds its level to a synth source already too loud (same `dry_level` in both runs; band pass rate, [synth-filter-2f](synth-filter-2f.md)).

An earlier version of this section compared the cabinet run with the run without the variable and reported 50 changed programs; that comparison mixed both effects.

## 7. Rerun

```bash
export NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --jobs 4
uv run python tools/lle_census_metrics.py measure --work W --out docs/research/data/census-fwroute-2026-12-26.csv
uv run python tools/lle_census_families.py --csv docs/research/data/census-fwroute-2026-12-26.csv --index W/index.jsonl --out docs/research/data/census-fwroute-2026-12-26-families.csv
```

For section 6, run `lle_census_native` twice with `NS4_WAVE_TABLES` set to the OS update, with and without `--fx-synth-cab` (same `--ticks` and `--event` as the census), link the census `lle/` and `oracle.stamp` into each work directory, then `measure`.

`DIR` is built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6. The run took about 80 minutes on 4 cores.

## Implications

- Order for synth work: filtered Analog layers first (LP12, LP24, Ladder24), then the `level` outliers of section 3, which are already large with effects off.
- `Dramatic Opening`, `Glow Chords Whl`, `Short Chords` and `Danceflr Peak MW` are the largest level gaps, all synth, all present with effects off.
- The piano Wah and Clav tail gaps belong to the piano oracle and the Wah port (package W6).

## Follow-ups

- Run `--mixed-piano` for the 72 programs with a piano and another engine, which here compare without their piano.
- Separate the oracle-settings change from the core change with one run of `main` at the 2026-12-24 commit.
