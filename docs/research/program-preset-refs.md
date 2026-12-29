# Preset references stored in a program

- **Checked:** 2026-12-28
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin` (field name list `Buffer_kMultiCom`), `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (384 programs, 544 section presets), `docs/research/arm-edit-params.csv`.
- **Question:** where does a program store which Organ, Piano and Synth preset each section came from?

## 1. Layout

The stored widths of `arm-edit-params.csv` (fields with flag column 0), packed in the `Buffer_kMultiCom` order from payload bit 8, give 50..282 for `Edt_Com_k{Org,Pno,Syn}Preset*`. The same packing gives the known positions of transpose (30), tempo (35), Reverb GLOBAL (49) and SectionEnable (284). `PosStatus` and `NameShow` are not stored.

| Section | Position (10b) | Name hashes (32b) | Layer counts (2b) |
|---|---|---|---|
| Organ | 50 | 60 | none |
| Piano | 92 | 102 (A), 134 (B) | 166, 168 |
| Synth | 170 | 180 (A), 212 (B), 244 (C) | 276, 278, 280 |

## 2. Check against the backup

`python tools/ns4_preset_refs.py "<backup>.ns4b"` hashes every preset file name with `nord_name_hash` and compares.

| Slot | Programs with a hash | Hash names a preset of the backup |
|---|---|---|
| Organ | 32 | 30 |
| Piano A / B | 65 / 27 | 63 / 20 |
| Synth A / B / C | 175 / 116 / 84 | 154 / 108 / 74 |

A 32-bit hash matching by chance is negligible, so the positions and widths are VERIFIED. The misses are read as presets renamed or removed after the program was stored (not checked).

The stored position equals `bank * 64 + location` of the named preset in part of the programs only (for example 64 = bank 1 location 0). It is read as the list index at the time of the Store (ASSUMED); the hash identifies the preset.

## Implications

- `GlobalProgramDecoded::preset_refs` holds the fields. Nothing in the sound reads them.
- A screen could name the preset of a section by hashing the preset names of the open backup. That is UI work and is not done here.

## Follow-ups

- None.
