# Program GLOBAL effect flags and the master compressor

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin` (field tables), `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (384 programs), `docs/research/arm-edit-params.csv`.
- **Question:** where does a program store the Compressor / Delay / Reverb GLOBAL switches and the "master compressor", how many factory programs use them, and what do they change in the engine?

## 1. Bit positions

`Buffer_kMultiCom` lists the program-wide fields in bitstream order. Packing the stored widths of `arm-edit-params.csv` (flag column 0) from payload bit 8 reproduces the split bits (8..30), transpose (30..35), tempo (35..43) and section enables (284..290) already decoded. It puts `Edt_Com_kEffects{Cmp,Dly,Rvb}Global` at bits **47, 48, 49**.

Firmware check (`tools/arm_program_globals.py`, the program is recalled by the booted firmware, no bit is poked): the Reverb GLOBAL value cell equals bit 49 in 122 of 122 recalled programs, the 40 with the flag among them ([data/program-globals-recall.json](data/program-globals-recall.json)). No handler asks for the Compressor or Delay GLOBAL value during a recall, so bits 47 and 48 rest on the field order (VERIFIED order and width, position anchored by 49) and on s3.

```bash
python tools/arm_program_globals.py check "<backup>.ns4b" docs/research/data/program-globals-recall.json
```

## 2. Factory use

| Flag | Programs |
|---|---|
| Reverb GLOBAL | 40 |
| Compressor GLOBAL | 7 |
| Delay GLOBAL | 5 |
| Any | 45 of 384 |

## 3. What the stored blocks hold

Every program with a flag stores that effect's settings identically in all seven layer blocks (decoded fields, morph fields excluded):

| Effect | Flag set: identical | Flag clear: identical |
|---|---|---|
| Compressor | 7 of 7 | 193 of 377 |
| Delay | 5 of 5 | 151 of 379 |
| Reverb | 40 of 40 | 14 of 344 |

So the firmware keeps the blocks in step while a mode is on, and the source layer does not matter for a factory program. For Compressor and Delay the flag changes nothing the engine renders.

## 4. Master compressor

The firmware edit-parameter table has **no master compressor id**. The program's only compressor values are the per-layer ones (`Edt_Effects_kCmp*`); Compressor GLOBAL is the single-compressor mode. MIDI CC 117 ("Compressor Amount") is a panel control, not a stored field. `GlobalProgramDecoded::master_compressor` therefore always reads 0, and the engine's master-bus compressor is not fed by any program.

## 5. Engine A/B (opt-in `--program-fx-global`)

The 45 flagged programs, default options with and without the switch, four notes, 3 s, samples loaded from the backup: overall level changes by less than 0.005 dB and the difference signal is **-78 dB or lower** relative to the render (6 programs bit-identical). The engine's global reverb runs one linear reverb in place of identical per-layer ones.

This does not port one firmware effect: under Reverb GLOBAL the layer sender uses scale cells 2.5 (piano) and 3.25 (synth) in place of 1.0 ([piano-receiver-scale](piano-receiver-scale.md) s6.2, VERIFIED on the sender). The scaled word goes to the row that replaces the level slot, so the net level does not change and no gain is added ([reverb-global-cell](reverb-global-cell.md) s7).

## Implications

- The decode is in `cbin/program_flags.rs`; the engine switch is opt-in and tagged ASSUMED in the parity variants.
- The census row "global/group effects, the master compressor" is closed for GLOBAL; GROUP is not stored; there is no master compressor field.

## Follow-ups

- None for the scale cells: [reverb-global-cell](reverb-global-cell.md) s7.
