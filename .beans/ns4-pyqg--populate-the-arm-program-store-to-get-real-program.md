---
# ns4-pyqg
title: Populate the ARM program store to get real program names on the OLED
status: in-progress
type: task
created_at: 2026-11-14T14:50:24Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-xc5n
---

## Context

The program memory is four 64 KB I2C EEPROMs (0x50..0x53); a blank store shows <empty> (research note s6). The record format and directory keys are not decoded.

## Higher Goal

Capture the Program home, Organize and Store screens with real names.

## Acceptance Criteria

- [x] Identify the Store key (`(0x10, 0, 1)`), capture the I2C writes of a Store and decode the record header and name field (`tools/arm_store.py`; research note s13).
- [x] Replay them as an initial EEPROM image (local only) and show a real name on the home screen (`A:11` / `Studio Grand`, Organize list, section rows).
- [x] Identify Program 1, 2, 5, 6, Page and Layer Init keys; capture the System / Sound / Output / Pedal menus (all 56 pages of the seven menus).
- [ ] Identify Undo (Shift + Solo) and make the encoders effective (decoded to counters, no consumer reached); decode the directory entry for more than one program.

## Out of Scope

Committing EEPROM images or firmware data.

## Summary of Changes

- `tools/arm_store.py` (+ tests): cluster / record layout of the program volume, `store_current` (Store key twice with Memory Protect forced off at `0xC0150540`, then the storage task step `0xC0240518` called by hand), 256 KB image join / split, CLI `store`.
- `tools/arm_screens.py`: `Session.load_eeproms`, `Session.turn` (encoders), `boot --eeprom`, `sweep --shift`; `tools/arm_keys.py`: `ENCODER_PAIRS`, `encoder_steps`.
- Finding: Store is `(0x10, 0, 1)`, gated by Memory Protect; a Store writes a RAM cache that the storage task flushes; the record is 128-byte clusters, `size`, CRC-32 of the 824-byte body, a 24-byte name outside the CRC.
- `docs/research/arm-oled-render.md` s11 to s14, `docs/specs/arm-oled-render.md` v1.2.
- Left: Undo key, encoder consumer, several programs (directory entry), Store As name.

## 2026-12-23

`crates/nord-lle/src/program_store.rs`: the record body is the `.ns4p` bytes `0x2C..` under the same CRC-32, so one backup program can replace the record of a local template image. The directory entry (more than one program, other locations) is still not decoded.

2026-12-26 sweep: left: the directory entry for more than one program (`crates/nord-lle/src/program_store.rs` says not decoded). The other two parts of that box are met: Undo is key id 21 and the encoders edit values ([arm-oled-render](../docs/research/arm-oled-render.md) s16, s17).

2026-12-26 (later): several programs work without a directory: `program_store::with_programs` lays up to 73 records with file ids from 1 and the boot shows them from `A:11` on. A Store writes no location; where the instrument keeps it is not found ([arm-oled-render](../docs/research/arm-oled-render.md) s13). The box stays open on that part.

2026-12-26 (LLE session): writing bank and location into stream `+36` of a record does not move it off `A:11` ([arm-oled-render](../docs/research/arm-oled-render.md) s13). The location store is still not found. Next lead: schedule the firmware's storage task (only its flush step runs here) and look for what it writes after a Store to another slot.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** Schedule the firmware storage task in the LLE and record what it writes after a Store to another slot (OS update and factory bank). Full remainder: Directory entry or location store for more than one program is not decoded.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Program store for more than one program not decoded.
