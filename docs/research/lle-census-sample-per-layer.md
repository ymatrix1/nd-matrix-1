# LLE census: each Sample layer plays its own sample

- **Checked:** 2026-12-31 (bean `ns4-lcsm`)
- **Sources (local, never committed):** OS v1.66 images, factory bank v1.66; `lle_census_native`, `lle_engine_run`, `tools/lle_full_census.py`.
- **Question:** which LLE census lanes still play one stand-in sample on every Sample layer, and does the current census load each layer's own?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Lanes

| Lane | Sample on each layer |
|---|---|
| `tools/lle_full_census.py` (the current 384 program census) | the program's own: `--sample` for the first sounding layer, `--sample-layer` for each layer with another file |
| `tools/lle_program_census.py`, `tools/lle_sy_layers_census.py`, `lle_parity_census.py` (older) | one stand-in. Reason: they run `lle_golden`, whose `sy-key` scenario binds one `arm/sample.nsmp4` to every SAMPLE layer. Their sample levels are not parity figures ([lle-program-census-384](lle-program-census-384.md), [lle-sy-layers-census](lle-sy-layers-census.md)) |

## 2. All 384 programs resolve

`lle_census_native` now writes `sample_stand_in` in each index row: the sounding SAMPLE layers whose sample id names no file of the backup (the oracle would give them another layer's file). `lle_census_metrics` turns a non-empty list into the flag of the same name. VERIFIED (run):

| Factory programs | Count |
|---|---:|
| All | 384 |
| With a sounding Sample layer | 113 |
| Of those, two or more different samples | 62 |
| With a layer in `sample_stand_in` | 0 |

## 3. The LLE plays the per-layer files

The 62 programs with different samples, dry oracle run, per-layer files against the first layer's file on every layer ([data](data/lle-census-sample-per-layer.csv)). EMPIRICAL, one run each.

| Result | Programs |
|---|---:|
| Host buffer differs | 54 |
| Of those, host RMS differs by more than 1 dB | 28 |
| Host buffer identical | 8 |
| Failed runs | 0 |

Host RMS, per-layer minus shared: -3.7 to +9.1 dB, median absolute 1.1 dB over the 54. The 8 identical programs are probably ones whose other layer does not sound at note 60 (split zone or a morph at zero); not checked per program (ASSUMED).

## Implications

- Sample rows of the full census compare the named samples. Stand-in levels remain only in the older lanes.
- This does not show that a sample's level or pitch matches the instrument.

## Follow-ups

- Say per program why the 8 identical renders are identical.
