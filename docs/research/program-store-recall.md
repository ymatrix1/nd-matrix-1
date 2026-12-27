# Firmware recall of a stored program

- **Checked:** 2026-12-27
- **Sources:** OS v1.66 ARM images (`ns4 inspect --unpack`), EEPROM image from `tools/arm_store.py`, boot and recall with `tools/arm_program_load.py` / `arm_edit_capture.py` under `unicorn`. Local only.
- **Question:** does the firmware read what `ProgramState::export_into` writes for the program-wide panel state?

## Method

A default program was loaded into the engine and edited: scene I = Organ B, Piano B, Synth B; scene II = Piano A; panel Transpose -4; Organ B Vibrato / Chorus C2; Piano B in zone 3. The exported `.ns4p` was put in the EEPROM Store record, the firmware booted, and the value cells of the edit parameters read.

## Result

| Edit parameter (id) | Written | Firmware holds |
|---|---|---|
| `kTransposeEnable`, `kTransposeValue` (`0xd8`, `0xd9`) | 1, -4 | 1, -4 |
| `kSectionEnable{Org,Pno,Syn}_I` (`0x9a..0x9c`) | 1, 1, 1 | 1, 1, 1 |
| `kSectionEnable{Org,Pno,Syn}_II` (`0x9d..0x9f`) | 0, 1, 0 | 0, 1, 0 |
| `kLayerEnable{Org,Pno,Syn}_I` (`0xae`, `0xb4`, `0xa1`) | layer B (2) | 2, 2, 2 |
| `kLayerEnable{Org,Pno,Syn}_II` (`0xb0`, `0xb6`, `0xa3`) | stored A (1) | 1, 1, 1 |
| `kVibratoTypeB3` (`0x168`) | 3 (C2) | 3 |
| `Edt_Pno_kKbZone` (`0x14d`) | A 5, B 9 | 5, 5, 9, 9 |
| `Edt_Org_Preset_kVibratoEnable` (`0x16c`) | B on | 0 |

## Limits

- `0x16c` also reads 0 for a file with the vibrato bit of both organ layers set by hand, so this harness does not load that parameter at recall (see [arm-organ-messages](arm-organ-messages.md)): the vibrato on bit stays unverified against the firmware. Its position is the one the decoder reads.
- One program, default values elsewhere.

## Implications

The stored transpose, layer scenes, B3 vibrato type and piano zone are read as written.

## Follow-ups

SUSTPED, PSTICK, KB Hold and the GLOBAL flags are not written by STORE yet (bean).
