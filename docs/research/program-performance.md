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

## 4. KB Hold behaviour (2026-12-23)

`tools/arm_arp_hold_scene.py` (booted v1.66, a patched factory program, arpeggiator on) sends keys on the keybed link. `VERIFIED` (run), ARM only: no DSP audio and no hardware.

| Case | Firmware | Native with `--program-performance` |
|---|---|---|
| Stored common Hold on | The value cell reads 1 after the recall and the chord runs on after release | same |
| Latch, replace, partial release, panel toggle, scene switch | [arp-hold-scene](arp-hold-scene.md) | same (`engine/tests_arp_scene.rs`) |
| Common Hold on, layer A switch (`+134`) off | Releasing the keys stops the layer's arpeggio | same (`synth/tests_perf.rs`, `kb_hold_exclude`) |

```bash
ARGS="target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --eeprom target/oled/eeprom.bin"
uv run --with unicorn python tools/arm_arp_hold_scene.py $ARGS --program SmoothLead.ns4p --hold 1 --no-layer-hold A \
    --set A.run=1 A.mode=0 A.pattern_on=0 A.mst_clk=0 A.rate=100 --script +71,+76,w700,-71,-76,w500
```

Not run: Hold on a layer that plays without the arpeggiator, and the pitch stick switches and ranges with the stick moved.

## Implications

- 2026-12-26: KB Hold is applied by default ([D1678](../decisions/D1678-program-kb-hold-by-default.md)). The pitch stick part below stays opt-in.
- Opt-in `--program-performance` applies them. The KB Hold part is now compared with the firmware for arpeggiator layers (section 4). The switch also carries the pitch stick switches and ranges, whose behaviour is not compared, so a default flip has to cover or split those.
- The KB zone per sound listed by the census was already decoded and applied by default (`--firmware-routing`, D73).

## Follow-ups

- Compare Hold on a sustained layer without the arpeggiator, and the pitch stick behaviour, with the firmware.
