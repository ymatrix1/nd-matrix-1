# The settings file (`Settings.ns4t`)

- **Checked:** 2026-12-28
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin` (field name list `Buffer_kSysCom`), `Settings.ns4t` of `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, `docs/research/arm-edit-params.csv`.
- **Question:** which settings does the file hold, and at which bits?

## 1. Layout

The 76-byte payload starts with the tag `0x42`. The stored fields (flag 0 of the edit table) of `Buffer_kSysCom` follow from bit 8, in list order, with their stored widths, and end at bit 249. This is the rule that gives the known program header positions ([program-preset-refs](program-preset-refs.md)). `tools/ns4_settings.py` holds the list and prints a file.

## 2. Check against the factory file

`python tools/ns4_settings.py --check "<backup>.ns4b"` compares each field with its firmware default. The factory file holds the default in 27 of the 29 fields with a nonzero default; the other two are `PedalRotorType` (2) and `PedalFootSwitch2Func` (0). The distinctive defaults (Sub bus outputs 1, 4, 5; MIDI Extern channels 13, 14, 15; Dual KB 16; Leslie balance 2; output choices 8, 7, 7, 7) sit at the computed bits, so the positions are VERIFIED. The bytes after bit 249 are not explained by this list.

## 3. Value coding

- Levels and choices are stored as the value or the menu index. The menu orders of the loaded settings equal the manual's lists, and each default index is the default entry.
- A raw value above the field maximum is read as two's complement. EMPIRICAL: the program Transpose rule; the factory file holds no negative value.
- Global output choices: 0..6 as the menu, 7 the arrow, 8 the Rotary's Auto (its default).

## Implications

- System, sound and output settings load (`cbin/settings_file.rs`).
- MIDI and pedal settings are decoded by the tool only.

## Follow-ups

- A user file with negative Fine Tune and non-default MIDI and pedal settings would check the sign rule and allow loading the rest.
