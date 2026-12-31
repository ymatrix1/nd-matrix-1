# Organ SUSTPED from the program

- **Checked:** 2026-12-30
- **Sources (local, never committed):** OS v1.66 `bank0_CODE` / `bank0_SRAM` in the unicorn harness and in the LLE (`lle_engine_run`), factory bank v1.66, `tools/arm_organ_sustped.py`, `tools/lle_organ_sustped.py`.
- **Question:** which program bits are the organ SUSTPED, and does the firmware hold organ keys on the pedal when they are set?

## 1. Result

| Item | Result | Tag |
|---|---|---|
| Layer A, layer B | organ block bits `160`, `408` reach `Edt_Org_kSustainEnable` (`0x164`) of organ layer A, B through a program recall | VERIFIED (`arm_organ_sustped.py`) |
| Bit set, pedal down, key lifted | no PNO word at the key up; the key-off burst (121 words) at the pedal up | VERIFIED (same tool) |
| Bit clear | the burst at the key up | VERIFIED (same tool) |
| LLE, `B3 70s Rock` | bit clear: 127 messages at the key up, 9 at the pedal up; bit set: 9 and 130 | VERIFIED (`lle_organ_sustped.py`) |

The LLE run compares message counts only: without a boot log its audio output is silent.

```bash
C=target/fw_unpacked
uv run --with unicorn --with capstone python tools/arm_organ_sustped.py $C/bank0_CODE.bin $C/bank0_SRAM.bin \
    --eeprom target/oled/eeprom.bin "B3 70s Rock.ns4p"
uv run --with unicorn --with capstone python tools/lle_organ_sustped.py --lle-dir target/lle/img \
    --eeprom target/oled/eeprom.bin --work target/lle/organ-sustped "B3 70s Rock.ns4p"
```

## 2. Factory programs with a bit set

15 of 384: layer A in 14, layer B in 4 (`ns4 render-patch --notes 60,64,67 --sustain`, key up at 1 s, before and after). Ten render the same: their organ is not playing. Five change, peaks unchanged, no clamp added:

| Program | RMS 2 to 3 s, before | after |
|---|---:|---:|
| NS4 Palette | -35.5 | -35.6 |
| Space Drama II | -33.1 | -30.8 |
| Vintage Vox J3 | -74.3 | -33.0 |
| Church Layer 1 | -25.9 | -24.4 |
| Vibra-Spin Whl | -46.3 | -34.8 |

## Implications

- A program load now sets SUSTPED of the organ layers (D2026). `--legacy-organ-sustain-pedal` restores the released layers.
- An organ preset load and the pedals are unchanged. CC64 = 64 (half) releases by default, where the firmware holds: that stays under `--firmware-sustain-hold` ([D1590](../decisions/D1590-pedal-hold-and-restrike-stay-opt-in.md)).

## Follow-ups

1. The piano `0x150` SUSTPED bit of a program is still not decoded.
