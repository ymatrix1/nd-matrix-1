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
| Pump PED pedals | Triple Pedal Left or Middle, or the Foot Switch jack, set to Pump; CC 87 "Mod 1 Pump Pedal" (manual p.49, p.60) | ASSUMED for the ARM: not run |
| Engine before | CC 87 was not handled and no chain read the pedal value | VERIFIED (code) |
| What a press does | Type 11 caps the PUMP phase below full (`0x7F000000`) and the phase restarts when a counter changes: one duck per press fits that | ASSUMED |

## Engine

| Switch (off by default) | Behaviour |
|---|---|
| `--fx-wah-ped-rest` | A program or preset load puts a PED wah at the Rate knob, also after the pedal has moved; the next pedal movement wins |
| `--fx-pump-ped` | A loaded type 11 is a PED unit: it ducks once per rising edge of the pump pedal, through the engine pump model (duck length from the stored rate) instead of the firmware stage |

CC 87 is now read with or without the switch; only a PED Pump uses it. Both work whether the switch is set before or after the program load, and a rate edit keeps the Pump PED unit. The switches are not in the census list: they need pedal events.

## Implications

The Wah PED words are checked on the ARM, the load itself is not. The Pump PED switch has no committed check. The Wah switch stays off until a load is run. No factory program has Mod 1 on with type 9, so no factory render changes either way.

## Follow-ups

- ARM run of a program load on a type 9 program, then flip `--fx-wah-ped-rest`.
- A committed check for CC 87 on type 11.

## Reproduce

```bash
uv run --with unicorn python -I tools/arm_wah_ped.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/settled.snap
```
