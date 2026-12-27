# Cutoff factor 1.0 and the envelope law belong together: census over the synth programs

- **Checked:** 2026-12-26, `main` at `aae1aef4`, OS v1.66.
- **Sources (local, never committed):** chip images, factory backup v1.66, `lle_full_census.py` over the synth-only programs (225 oracle runs, 0 failed), `tools/synth_filter_variants.py` (new). Data (numbers and program names only, D20, D128): [synth-filter-variants-w18.csv](data/synth-filter-variants-w18.csv).
- **Question:** beans `ns4-dowg`, `ns4-o000`, `ns4-fcg1`. Do the fitted cutoff factors stand in for the short filter envelope, and what does the chip pair (factor 1.0, 127 semitone law) do on the factory programs?

## 1. Method

The wet native render of each program with one variant, against the same LLE render. `excess` is the summed amount over the census limits of level, colour, tail and width (`lle_census_variants.py`, limits ASSUMED). 111 programs sound in the oracle. All variants start from the four switches of D1595. `law` is `--synth-filter-law 1.0 --synth-knob-words`, `env` is `--synth-fw-env-law`, `lfo-gen` is `--synth-fw-lfo-gen`. EMPIRICAL, one deterministic note.

## 2. Result

| From | To | Summed excess | Better | Worse | Median abs colour gap, dB |
|---|---|---:|---:|---:|---:|
| `main` | D1595 | 259.7 to 179.0 | 47 | 17 | 5.9 to 5.1 |
| D1595 | + env | 179.0 to 174.1 | 17 | 12 | 5.1 to 5.0 |
| D1595 | + law | 179.0 to 160.1 | 37 | 27 | 5.1 to 4.9 |
| D1595 | + law + env | 179.0 to 141.1 | 41 | 13 | 5.1 to 4.1 |
| D1595 | + lfo-gen | 179.0 to 167.2 | 20 | 11 | 5.1 to 4.7 |
| + law + env | + lfo-gen | 141.1 to 126.4 | 18 | 8 | 4.1 to 3.7 |

| Program (excess) | D1595 | + law | + env | + law + env |
|---|---:|---:|---:|---:|
| Smooth Lead | 0.00 | 0.55 | 0.75 | 0.00 |
| Silk Pad | 3.97 | 2.60 | 2.69 | 1.53 |
| 12dB Sweep | 3.61 | 2.35 | 3.90 | 2.81 |
| Mega Line Whl | 0.85 | 0.05 | 0.85 | 0.05 |
| ScissorSplit Whl | 8.26 | 4.13 | 12.01 | 1.98 |
| Short Chords | 7.06 | 6.08 | 3.92 | 3.97 |
| Mirror Image Pad | 0.93 | 2.41 | 0.93 | 2.35 |
| Leaky Stabs II | 1.16 | 1.16 | 1.16 | 1.16 |

The largest losses of `law + env` against D1595 are Mirror Image Pad (1.4), Rich FM Pad Whl (0.8) and Dance Lead (0.6).

## Findings

- **The fitted factors partly stand in for the short envelope (EMPIRICAL).** Each half alone trades programs: on Smooth Lead each makes it worse and the pair does not. The pair is what matches the LLE ([synth-filter-env-amount-vs-lle](synth-filter-env-amount-vs-lle.md)).
- **The batch 2 listening test did not hear the pair.** Batch 2 carried the factor with the 8 octave envelope outside Ladder24 ([flip-batch-2-clips-vs-lle](flip-batch-2-clips-vs-lle.md) s1, [D1467](../decisions/D1467-the-native-default-follows-the-firmware-flip-batch-2.md)).
- **Clips (`ns4-fcg1`).** On Mega Line Whl the LLE supports factor 1.0 while the committed clip prefers the fitted value. Leaky Stabs II does not move with either switch. Without the clips the reason is not known.

## Implications

- No default changes ([synth-filter-clip-gap](synth-filter-clip-gap.md), [D1712](../decisions/D1712-filter-law-and-env-law-stay-opt-in.md)).

## Follow-ups

- Owner: listen to D1595 against D1595 plus `--synth-filter-law 1.0 --synth-knob-words --synth-fw-env-law`.
- Owner: score the 17 clips with that pair (`ns4-fcg1`).

## Reproduce

Run at `aae1aef4`: `synth_filter_variants.py` has since been turned into the opt-out form.

`DIR` and `BK` as in [synth-quiet-filter-w18](synth-quiet-filter-w18.md); `names.txt` holds the entry names of the rows with `engines` = `synth` in the census CSV.

```bash
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK --only-file names.txt
uv run python tools/synth_filter_variants.py --work W --backup BK \
    --out docs/research/data/synth-filter-variants-w18.csv
```
