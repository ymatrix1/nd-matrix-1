# The SY plays the library the firmware reads itself

- **Checked:** 2026-12-27, OS v1.66, release build.
- **Sources (local, never committed):** OS v1.66 images, the factory library `.ns4b` (RevK v1.66), six factory programs, `lle_engine_run`.
- **Question:** bean `ns4-lle4`: do SY voices produce audio from the library the firmware loads itself, with no file bound by the harness (OQ49)?

Tags follow `.agents/rules/provenance-in-code.md`. Derived values only.

## 1. What was missing

With `NS4_LLE_FLASH_IMAGE` the ARM's sample manager already scans the served flash ([lle-flash-reads](lle-flash-reads.md)), and a note sends the SY start words that name the ARM's own blocks. The SY chip's external-port chain had nothing behind those addresses. `EpChain::backing` now answers them from the same `LibraryFlash` (`nord_lle::sy_library`): a chain word is two flash halfwords of the same place, high first. `lle_engine_run` then

- does not bind any sample itself,
- turns the SY service feed on (the ARM claims the SY flash, [sy-pitch-entry-feed](sy-pitch-entry-feed.md)).

## 2. Run

```bash
NS4_LLE_FLASH_IMAGE=BK.ns4b NS4_LLE_FLASH_FIRST="name of the program's sample|..." \
  lle_engine_run --dir DIR --ticks 24000 --keep-boot-ports --volume 127 --fx-reverb off \
  --boot-gpio-ready --boot-budget 15000000000 --irq-tick-step 1 --note-on 12000:60:100 --wav out.wav
```

`DIR` holds the images without `SMP/` and an `arm/eeprom.bin` with the program. The boot takes 12.7 G ARM instructions (about 100 s here).

## 3. Against the harness bind

The same program and note with `--sample` / `--sample-layer` and `--sample-sty` (no flash image). The SY frames were recorded with a temporary patch that is not committed, and each voice was aligned on its own first non-zero frame.

| Program | Sample voices | Frames compared | Largest difference | Start, bound minus flash (interrupts) | Tag |
|---|---:|---:|---:|---|---|
| Acoustic Guitar | 1 | 5,411 | 0 | 2 | EMPIRICAL |
| Soul Bass Split | 2 | 5,404, 5,390 | 0 | 0 | EMPIRICAL |
| Pillow Fight | 2 | 5,410, 5,398 | 0 | 3, 4 | EMPIRICAL |
| Glass Pad | 1 | 5,403 | 0 | 1 | EMPIRICAL |
| Hangar Choir | 1 | 5,410 | 0 | 3 | EMPIRICAL |
| Breath Pad | 2 | 5,411, 5,399 | 0 | 2, 2 | EMPIRICAL |

The SY voices are bit identical. The host output after the voice cores and FX is not always: Soul Bass Split is identical sample for sample, Acoustic Guitar is within `3.4e-6` at a 4 frame shift, and three pads differ by up to `1.5e-2` (Pillow Fight), `8.4e-3` (Glass Pad) and `5.9e-4` (Hangar Choir). That these come from the later start against free running voice core state is ASSUMED, not traced. Breath Pad's host output was not compared.

Without `--sample-sty` the bound run is about 0.6 dB quieter than the firmware's on Acoustic Guitar: the firmware sends the sample's own `\0sty` tables, the harness bind does not.

## 4. Limits

- **Placement** is the backend's (archive order, ids from 1), not the instrument's (ASSUMED).
- **Capacity:** the served SY flash holds 103 of the 195 factory samples, so a program's samples are named in `NS4_LLE_FLASH_FIRST`. A sample that is not laid out gives no voice.
- **SMP:** with the SMP image present the SMP interrupt does not finish at pass 0 with this boot's messages (`pc 0x1c0f7f`), so these runs leave it out. Its pianos are not reached.
- The SY checksum job is dropped (ASSUMED, `sy_service_feed.rs`).
- A loop wrap, a held note longer than 0.25 s and hardware are not compared.

## Implications

- An SY voice needs no harness bind: the firmware's load, its start words and the chip's own unpacker give the same frames.

## Follow-ups

- The SMP boot stall, then the piano from the same flash (`ns4-lle4`).
