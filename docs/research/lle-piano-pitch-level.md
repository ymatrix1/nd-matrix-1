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

Velocity 80 for the key rows, key 60 for the velocity rows. Cents are against equal temperament; level is LLE minus native RMS over 0.55 to 1.35 s, both at DAC scale (the LLE host WAV plus 6.02 dB, section 1.1).

| File | Native cents | LLE cents | LLE minus native, cents | Level, dB |
|---|---:|---:|---:|---:|
| n28 | -13.8 | -14.2 | -0.4 | -0.1 |
| n36 | -11.2 | -11.5 | -0.3 | -1.2 |
| n48 | -9.3 | -9.9 | -0.6 | -0.7 |
| n60 | -2.1 | -2.6 | -0.5 | -0.6 |
| n67 | +2.9 | +2.4 | -0.5 | -0.4 |
| n72 | +1.4 | +0.9 | -0.5 | -0.4 |
| n84 | +5.8 | +5.4 | -0.5 | -0.4 |
| n96 | +19.7 | +19.2 | -0.5 | -1.4 |
| v20 | -2.2 | -2.7 | -0.5 | -0.6 |
| v50 | -2.2 | -2.7 | -0.5 | -0.6 |
| v110 | -1.9 | -2.4 | -0.5 | -0.6 |
| v127 | -1.8 | -2.3 | -0.5 | -0.6 |

- Pitch: the LLE and the native engine agree within 0.6 cents at all eight keys. The offsets from equal temperament are in both, so they come from the file (ASSUMED: stretch tuning).
- Level: the LLE is 0.4 to 0.7 dB under native at keys 48 to 84, the same within 0.1 dB over five velocities (31 dB of range), so the velocity layers follow the native engine. The outer keys read -0.1 (28), -1.2 (36) and -1.4 (96).
- Not checked: other pianos, spectrum, envelope and release, and hardware. The native engine is not the instrument, so this is agreement, not correctness.

### 1.1 The 6 dB of the first reading (2026-12-27)

The first table gave a constant -6.6 dB. 6.02 dB of it is the unit of the two files: an LLE host WAV holds the FX core 1 master words `x`, the DAC word is `fix(clip(2x))`, and a native render is a DAC fraction ([lle-amp-stage](lle-amp-stage.md) addendum 6, VERIFIED). `tools/lle_piano_check.py` now adds it (`--lle-gain-db 0` restores the raw reading). The FX1 piano word is on by default in the native engine, so it is not part of the gap. The rest, about -0.6 dB, is in line with the +0.42 dB (native above) of [piano-organ-lle-balance](piano-organ-lle-balance.md) on three acoustic sounds. Its cause is not traced.

Re-run on the same day (keys 48, 60, 72 and velocities 20, 127): the same raw figures.

## 2. The load op

| Fact | Tag |
|---|---|
| `0xC00C0444` is virtual slot 0 of a class whose vtable header is at `0xC02B06C8`. Its only reference in `bank0_CODE` is the vtable word `0xC02B06D0` (scan of every `B`, `BL` and literal word) | VERIFIED (static scan) |
| It takes an operation code: 1 (load), 2, 4; others return at once | VERIFIED (disassembly, local) |
| The function `0xC00C0A04` creates the objects and appends them to a list at offsets `+0xA4` (count) and `+0xA8` (entries) of the library object | VERIFIED (disassembly, local) |
| A scan for functions that use immediate offsets `+0xA4` and `+0xA8` between `0xC0090000` and `0xC00D0000` finds only parameter copies, no walker of the list | EMPIRICAL (a walker using a computed offset or a base `lib+0xA4` is not found by this scan) |

So the earlier result stands ([ffs-mount](ffs-mount.md) s6, s7): the caller of the load op is not found. Without it the firmware's own select takes another stroke (s10.6); the harness bind (`--library`) is what gives the results of section 1.

### 2.1 With the whole library served (2026-12-27)

The stream heads were fixed on 2026-12-26 ([ffs-mount](ffs-mount.md) s10), so this was repeated with the factory library served as flash (`NS4_LLE_FLASH_IMAGE`, `Velvet Grand` laid out first) and an EEPROM of two programs: at the boot the load op runs 0 times, and a Program Change to `Velvet Grand` runs the select once and the load op 0 times (EMPIRICAL, one run of a temporary probe in `library_flash_boot`). So the gap of [ffs-mount](ffs-mount.md) s10.6 stands: the select without the load op takes another stroke.

## Implications

- For listening and for parity work the harness bind is good enough for pitch, velocity and level (within 1.5 dB) on this piano.
- The `ns4-lle4` criterion "from the library the firmware loads itself" stays open.

## Follow-ups

- Run the scheduler task hypothesis: `ns4-pyqg` (the storage task is not scheduled in the LLE), with an execution watch on the vtable slot.
- Repeat section 1 on a mono piano, an electric piano and a layer B program.
