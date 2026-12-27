# Pitch and level of the bound piano in the LLE (`ns4-lle4`)

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 images, factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (program `A:61 Velvet Grand`, `Velvet Grand Med 6.1.npno`), `main` `126678aa`.
- **Question:** With the sound bound by the harness, does the LLE piano play the right note at the right level, and what calls the load on the instrument?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Pitch and level (EMPIRICAL, one program)

LLE, one run per key, key on at tick 12,000:

```bash
NS4_LLE_IIR_ACCEL=1 lle_engine_run --dir <images with the program EEPROM> --runs 1 --ticks 33600 \
  --keep-boot-ports --volume 127 --fx-routing firmware --note-on 12000:<key>:<vel> \
  --library <npno> --npno <npno> --wav lle/n<key>.wav        # v<vel>.wav for key 60
ns4 render-patch "Program/Bank A/Velvet Grand.ns4p" --backup <bank> --events <same note, onset 0.5 s> --wav native/n<key>.wav
python tools/lle_piano_check.py --lle lle --native native
```

Velocity 80 for the key rows, key 60 for the velocity rows. Cents are against equal temperament; level is LLE minus native RMS over 0.55 to 1.35 s.

| File | Native cents | LLE cents | LLE minus native, cents | Level, dB |
|---|---:|---:|---:|---:|
| n28 | -13.8 | -14.2 | -0.4 | -6.1 |
| n36 | -11.2 | -11.5 | -0.3 | -7.2 |
| n48 | -9.3 | -9.9 | -0.6 | -6.7 |
| n60 | -2.1 | -2.6 | -0.5 | -6.6 |
| n67 | +2.9 | +2.4 | -0.5 | -6.4 |
| n72 | +1.4 | +0.9 | -0.5 | -6.4 |
| n84 | +5.8 | +5.4 | -0.5 | -6.4 |
| n96 | +19.7 | +19.2 | -0.5 | -7.4 |
| v20 | -2.2 | -2.7 | -0.5 | -6.6 |
| v50 | -2.2 | -2.7 | -0.5 | -6.6 |
| v110 | -1.9 | -2.4 | -0.5 | -6.6 |
| v127 | -1.8 | -2.3 | -0.5 | -6.6 |

- Pitch: the LLE and the native engine agree within 0.6 cents at all eight keys. The offsets from equal temperament are in both, so they come from the file (ASSUMED: stretch tuning).
- Level: a constant offset of about -6.6 dB, equal to 0.1 dB over five velocities (31 dB of range) and within 0.8 dB over the keys. So the velocity layers follow the native engine. The offset itself is a gain convention between the two outputs (`--volume 127`, FX routing) and is not traced.
- Not checked: other pianos, spectrum, envelope and release, and hardware. The native engine is not the instrument, so this is agreement, not correctness.

## 2. The load op

| Fact | Tag |
|---|---|
| `0xC00C0444` is virtual slot 0 of a class whose vtable header is at `0xC02B06C8`. Its only reference in `bank0_CODE` is the vtable word `0xC02B06D0` (scan of every `B`, `BL` and literal word) | VERIFIED (static scan) |
| It takes an operation code: 1 (load), 2, 4; others return at once | VERIFIED (disassembly, local) |
| The function `0xC00C0A04` creates the objects and appends them to a list at offsets `+0xA4` (count) and `+0xA8` (entries) of the library object | VERIFIED (disassembly, local) |
| A scan for functions that use immediate offsets `+0xA4` and `+0xA8` between `0xC0090000` and `0xC00D0000` finds only parameter copies, no walker of the list | EMPIRICAL (a walker using a computed offset or a base `lib+0xA4` is not found by this scan) |

So the earlier result stands ([ffs-mount](ffs-mount.md) s6, s7): the caller of the load op is not found. Without it the firmware's own select takes another stroke (s10.6); the harness bind (`--library`) is what gives the results of section 1.

## Implications

- For listening and for parity work the harness bind is good enough for pitch and velocity on this piano.
- The `ns4-lle4` criterion "from the library the firmware loads itself" stays open.

## Follow-ups

- Run the scheduler task hypothesis: `ns4-pyqg` (the storage task is not scheduled in the LLE), with an execution watch on the vtable slot.
- Repeat section 1 on a mono piano, an electric piano and a layer B program.
