# Stored layer focus of a program

- **Checked date:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin` / `bank0_SRAM.bin`, `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (384 programs), [arm-edit-params.csv](arm-edit-params.csv); derived numbers in [data/layer-focus-recall.json](data/layer-focus-recall.json). Tool: `tools/arm_program_focus.py`.
- **Question:** where does a program store the focused layer of each section, and what does the firmware do with it?

## 1. Bit positions

The parameter registry lists each section's program fields as `LayerFocus*_I`, `LayerEnable*_I`, `LayerFocus*_II`, `LayerEnable*_II` (ids `0xAD..0xB0` Organ, `0xB3..0xB6` Piano, `0xA0..0xA3` Synth). The layer enable bits were already known (block bits 9..11 and 12..14; Synth 10..13 and 15..18), so the focus sits in front of each.

| Section | Payload byte | Width | Scene I bit | Scene II bit | Values |
|---|---|---|---|---|---|
| Organ | 45 | 1 | 8 | 11 | 0 A, 1 B |
| Piano | 180 | 1 | 8 | 11 | 0 A, 1 B |
| Synth | 327 | 2 | 8 | 13 | 0 A, 1 B, 2 C |

## 2. Firmware recall

The recall copies the field into the focus word of the section table ([engine-routing](engine-routing.md) s7). 30 factory programs, chosen to cover every stored value of every section and scene, were recalled by the booted firmware (nothing poked):

| Compared | Result |
|---|---|
| Scene I and II focus words of the three sections against the file bits | 30 of 30 |
| Live view focus (scene I) against the rule of s3 | 30 of 30 |

## 3. Fallback for a layer that is off

The view refresh (`0xC00F8AB4..0xC00F8BE4`) first reads an empty layer mask as layer A, then keeps the stored focus when that layer's mask bit is set, and else takes the lowest layer whose bit is set. 12 of the 30 recalls differ from the stored value for this reason.

```bash
B="<backup>.ns4b"; C=target/fw_unpacked
python tools/arm_program_focus.py decode "$B"
python tools/arm_program_focus.py check "$B" docs/research/data/layer-focus-recall.json
# again from the firmware (eeprom.bin: arm_screens.py boot, then arm_store.py store)
uv run --with unicorn python tools/arm_program_focus.py recall "$B" $C/bank0_CODE.bin $C/bank0_SRAM.bin \
    --eeprom target/oled/eeprom.bin --out target/focus.json "Bank A/B3 Shade"
```

## 4. Against the demo video

| Program | Stored scene I focus | Video ([visual-style-and-panel](../specs/visual-style-and-panel.md) 4.2a) |
|---|---|---|
| `B3 Chords n Solo` A:14, `B3 Jazz Split` A:24, `B3 Praise Split` A:34 | Organ B | B |
| `Space Drama II` A:38 | Synth A (A and B on) | A |

`B3 Shade` (A:54) has both Organ layers on and stores A: the earlier "highest enabled layer" rule showed B there.

## Implications

- Decode: `cbin/layer_focus.rs` (`GlobalProgramDecoded::layer_focus`, `ProgramDecoded::layer_focus(scene_ii)`).
- The Modern UI takes the focus of its current Layer Scene on a load and swaps it on a scene switch.
- The engine does not use the focus.

## Follow-ups

- The live view of Layer Scene II was not driven: its stored words are verified, its fallback rests on the shared loop.
- Preset Library files (`.ns4o`, `.ns4n`, `.ns4y`) were not checked for a focus field.
- The engine export does not write the panel's focus back; STORE keeps the stored bits.
