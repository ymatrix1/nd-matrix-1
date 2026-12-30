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

## 5. Synth pitch stick on the ARM (2026-12-28)

`tools/arm_pstick_synth.py` recalls `Smooth Lead` with the layer A switch and range patched, holds a note and sends MIDI pitch bend. The ARM writes the bend of each layer, in semitones as Q8.24, to word 0 of its common block (`DM(0xE02E8 + 32 L)`). Numbers: [data/pstick-synth-bend.csv](data/pstick-synth-bend.csv). `VERIFIED` (run), ARM only, OS v1.66.

| Case | Word of layer A |
|---|---|
| Switch off | none; layers B and C still get theirs |
| Range `1 semi`, `2 semi` | `R x` |
| Range `3 semi` .. `12 semi` | `2 x + (R - 2) x^2`, odd in `x` |
| Range `-12`, `-24` | as `2 semi` upwards; as `12` / `24` downwards |

`x = (value - 8192) / 8192`. The engine took the two negative entries as an inverted stick and every range as linear. Piano (linear, 2 semitones) is [arm-control-laws](arm-control-laws.md) s5.

**Organ and Piano routing** (`tools/arm_pstick_route.py`, [data/pstick-route.csv](data/pstick-route.csv), `VERIFIED` run, ARM only): with the Organ switch off a bend writes no DSP word that follows the stick (`B3 Chords n Solo`); on, four words follow it. A sounding piano voice (`Velvet Grand`) gets no step word with `Edt_Pno_kPStickEnable` 0 and one with 1. The program bit to value cell step is the recall of section 2. The size of the Organ bend (2 semitones) is not checked against the firmware: it stays `EMPIRICAL` (manual p.18).

**With the stick moved** (factory programs, note 48, bend to each end, effects off; lowest partial within 12 dB of the strongest, `EMPIRICAL`, one run). Semitones up / down:

| Program (stored range) | LLE | `main` before | This change |
|---|---:|---:|---:|
| `4 Osc Funk Bass` (`-12`) | 2.0 / -12.0 | 2.0 / -2.0 | 2.0 / -12.0 |
| `Dance Lead` (`-24`) | 1.9 / -23.9 | 2.0 / -2.1 | 2.0 / -24.0 |
| `J3 Super Sawz` (`7`) | 6.9 / -7.0 | 2.0 / -2.1 | 6.9 / -7.0 |

Panel before and after a load (`Cute Orchestra`: Synth stick off; `4 Osc Funk Bass`: range `-12`):

![Panel before and after](../img/gui/program-pitch-stick.png)

The XY pad label on a `-12` program:

![XY pad label](../img/gui/program-pitch-stick-xy.png)

## Implications

- 2026-12-26: KB Hold is applied by default ([D1678](../decisions/D1678-program-kb-hold-by-default.md)). The pitch stick part below stays opt-in.
- 2026-12-28: the Synth switch and ranges are compared with the firmware (section 5), so `program_performance` is on by default ([D1966](../decisions/D1966-program-pitch-stick-by-default.md)), `--legacy-program-performance` turns it off.
- The KB zone per sound listed by the census was already decoded and applied by default (`--firmware-routing`, D73).

## Follow-ups

- Compare Hold on a sustained layer without the arpeggiator, and the size of the Organ bend, with the firmware.
