# Clav variation: does it change the sound?

- **Checked:** 2026-12-24
- **Sources (local, never committed):** OS v1.66 (`target/fw_unpacked`), the factory backup (`Program/Bank A/Classic Wah Clav.ns4p`, `Piano/Clavinet/Clavinet D6  6.1.npno`), an EEPROM image from `arm_store.py`; `tools/arm_clav_variation.py`.
- **Question:** `piano.clav_variation` is decoded and no engine code reads it (census row "effect UNCONFIRMED"). Does the value change what the firmware does?

## 1. Which factory programs store it

All of them use `Clavinet D6  6.1` (name hash `0x20cbfa74`), the only D6 file of the backup. Values are the stored two bits (`cbin/piano_preset.rs`); the census counted the 6 programs whose Clav layer sounds in a scene.

| Program | Layer A | Layer B |
|---|---|---|
| Classic Wah Clav | 2 | |
| Clav LFO Wah Whl | 1 | |
| Bounce Clav | 2 | |
| Rotor Clav | 2 | |
| Snappy D6 | 1 | 2 |
| Chop Sync Whl | | 3 |
| Spin EP Whl (layer not in a scene) | | 1 |

## 2. Method

`Classic Wah Clav` is stored in the EEPROM Store record once per value, so only the two variation bits differ. The firmware boots and recalls the program itself; the `.npno` is served through `arm_piano_load.LibraryStub` and bound by the firmware select method; notes go in over UART2 MIDI. Captured: every edit dispatch of the recall (`0xC00CC4F0`), every DSP / SMP message of the recall (ports rebuilt at the first dispatch, because the static initialiser clears them), of loading and selecting the sound (two ticks after included), and every message of each note-on (40 ticks) and note-off (40 ticks).

```bash
C=target/fw_unpacked
python tools/arm_clav_variation.py $C/bank0_CODE.bin $C/bank0_SRAM.bin --ns4b "<backup>.ns4b" \
    --program "Program/Bank A/Classic Wah Clav.ns4p" --variant 0 --out target/clav/v0.json
python tools/arm_clav_variation.py $C/bank0_CODE.bin $C/bank0_SRAM.bin --ns4b "<backup>.ns4b" \
    --program "Program/Bank A/Classic Wah Clav.ns4p" --variant 2 --out target/clav/v2.json
# the same for --variant 1 and 3
python tools/arm_clav_variation.py --compare target/clav/v0.json target/clav/v2.json
```

## 3. Result

| Check | Outcome |
|---|---|
| Parameter value after the recall (`Edt_Pno_kVariation` `0x155`, layer A value cells) | follows the patched bits: 0, 1, 2, 3 (VERIFIED, run) |
| Note-on and note-off messages, values 0 to 3, notes 36 / 60 / 84 at velocities 40 / 100 | identical, 1,086 per note (VERIFIED, run) |
| Recall messages, values 0 to 3 | identical, 18,863 (VERIFIED, run) |
| Sound load and select messages, values 0 to 3 | identical, 6 (VERIFIED, run) |
| Edit dispatches of the recall, values 0 to 3 | identical, 150 (VERIFIED, run) |
| Control: the capture is sensitive | velocity 40 vs 100 changes 65 messages, note 36 vs 60 changes 68 |

This agrees with what was already known about the live edit: it posts two trigger words of `1.0` whatever the value ([arm-organ-messages](arm-organ-messages.md)), and starts no load or select ([keydown-paths](keydown-paths.md)).

**Limits.** OS v1.66 only; one program and layer A (the other programs use the same sound and the same code path); no pedal or controller was moved; the DSP and SMP chips were not run, the comparison is of the words the ARM sends them.

## Implications

- The variation has no effect on the sound of the Clavinet D6 in OS v1.66. The engine is right not to read it; nothing is ported and no switch is added.
- The census rule `piano.clav_variation` is removed: it is not a gap. The counts were updated by removing that rule from `feature-gaps.json` (piano `unmodelled` 6 to 0, programs with any `unmodelled` feature 307 to 304: A:62, B:62 and D:72 had no other one).

## Follow-ups

- Another sound library or OS version may use the field: repeat the run if a second Clav file appears.
