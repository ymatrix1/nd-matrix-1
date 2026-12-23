# Program KB Hold and pitch stick switches

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin` (field tables), the factory backup, `docs/research/arm-edit-params.csv`.
- **Question:** where does a program store KB Hold and the pitch stick switches, and how many factory programs store a non-default value?

## 1. Positions (`cbin/program_perf.rs`)

| Field (`Edt_...`) | Payload position | Default | Programs away from it |
|---|---|---|---|
| `OrgCom_kOrgPStickEnable` | organ section bit 76 | off | 0 |
| `Pno_kPStickEnable` | piano section bits 120 (A), 216 (B) | off | 15 layer slots |
| `Syn_kPStickEnable` | synth layer block +66 | on | 20 layer slots |
| `Syn_kPitchStickRange` | synth layer block +67, 4 bits | index 1 (2 semi) | 16 layer slots |
| `SynCom_kKbdHoldEnableCommon` | synth section bit 207 | off | 3 programs |
| `Syn_kKbdHoldEnableLayer` | synth layer block +134 | on | 72 layer slots |

The layout is the `Buffer_kOrgCom`, `kPno`, `kSynCom` and `kSynLay` field order with the widths of `arm-edit-params.csv`. Layer-slot counts include layers that do not sound.

## 2. Firmware check

`tools/arm_program_perf.py` recalls a program on the booted firmware and reads the value cells; every program with a non-default value and every 12th of the others are compared ([data/program-performance-recall.json](data/program-performance-recall.json)). Result: **94 of 94 equal**, 67 of them with a non-default value.

```bash
python tools/arm_program_perf.py check "<backup>.ns4b" docs/research/data/program-performance-recall.json
```

## 3. Effect on audio

None of these changes a note played with the stick centred and KB Hold off. KB Hold on (3 programs) latches notes after release. The pitch stick switches and range only act when the stick moves.

## Implications

- Opt-in `--program-performance` applies them. The engine's KB Hold latching is not compared with the firmware, so it is not a default.
- The KB zone per sound listed by the census was already decoded and applied by default (`--firmware-routing`, D73).

## Follow-ups

- Compare the engine KB Hold behaviour (new chord replaces the held one) with the firmware key path.
