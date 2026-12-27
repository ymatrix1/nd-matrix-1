# Wah PED and Pump PED: what the pedal does

- **Checked:** 2026-12-24; Wah PED run on the ARM 2026-12-26
- **Sources:** Nord Stage 4 manual p.49, p.60 and its MIDI list; [fx-mod-types](fx-mod-types.md) s7 (the WAH and PUMP routines, verified against the DSP oracle); the engine code.
- **Question:** what moves the position of the PED variations of Mod 1, and what happens with no pedal?

## Findings

| Item | Finding | Tag |
|---|---|---|
| Wah PED pedal | An expression pedal on Ctrl Ped; with none connected the Rate knob sets the position (manual p.49) | VERIFIED for CC 11 on the ARM (`tools/arm_wah_ped.py`); the pedal jack is not emulated |
| Words | CC 11 `v` writes `12800 + 16384 v` and `v / 128` to each WAH record; CC 4 writes neither. A type select and a rate edit send the Rate knob again, also after CC 11: the last writer wins | VERIFIED (ARM, units 0 and 3) |
| Program load | Not run. The engine's switch takes it to be a type select | ASSUMED |
| Wah routine | Type 9 reads the position word `c[-16]`, the value of the rate id ([fx-mod-types](fx-mod-types.md) s7) | VERIFIED routine |
| Engine before | A program load wrote the Control Pedal value, 0 when no pedal had moved | VERIFIED (code) |
| Pump PED pedals | Triple Pedal Left or Middle, or the Foot Switch jack, set to Pump; CC 87 "Mod 1 Pump Pedal" (manual p.49, p.60) | VERIFIED for CC 87 (2026-12-27); the jacks are not emulated, ASSUMED |
| CC 87 on the ARM | A value of 64 or more after one below increments `c[-0x15]` of a type 11 unit (the PUMP restart counter); 63 or less re-arms; nothing on release or hold; no write on a type 10 unit (LFO) | VERIFIED (`tools/arm_pump_ped.py`, units 0 and 3) |
| Engine before | CC 87 was not handled and no chain read the pedal value | VERIFIED (code) |
| What a press does | Type 11 caps the PUMP phase below full (`0x7F000000`); the counter change restarts it: one duck per press | VERIFIED (ARM counter, routine s7) |

## Engine

| Switch | Behaviour (`--fx-wah-ped-rest` is off by default) |
|---|---|
| `--fx-wah-ped-rest` | A program or preset load puts a PED wah at the Rate knob, also after the pedal has moved; the next pedal movement wins |
| `--legacy-pump-pedal` | Turns off the default ([D1792](../decisions/D1792-pump-pedal-reaches-a-ped-pump-by-default.md)): each press writes the restart counter of a loaded type 11 firmware stage; a panel Mod 1 Pump with PED ducks once per press through the engine model (duck shape ASSUMED) |

CC 87 is read with or without the switches; only a PED Pump uses it. Both work whether the switch is set before or after the program load, and a rate edit keeps the Pump PED unit. Neither is in the census list: they need pedal events.

## Implications

The Wah PED words are checked on the ARM, the load itself is not. The Pump PED press is checked on the ARM and on by default. The Wah switch stays off until a load is run. No factory program has Mod 1 on with type 9, so no factory render changes either way.

## Follow-ups

- ARM run of a program load on a type 9 program, then flip `--fx-wah-ped-rest`.
- The pump jack path (no pedal board in the harness).

## Reproduce

```bash
uv run --with unicorn python -I tools/arm_wah_ped.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/settled.snap
uv run --with unicorn python -I tools/arm_pump_ped.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/settled.snap
```
