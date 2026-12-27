# Why the LLE rendered the hardware-comparison programs silent (`ns4-axzd`)

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 images built as in [hardware-comparison](hardware-comparison.md) s3 (public update file), factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, one EEPROM per program from `tools/make_program_eeprom.py -`. `lle_engine_run` at `main` `126678aa`.
- **Question:** Why do the piano, pad and Farfisa segments of `hw_compare_segments.json` render silence in the LLE, and is the 3.4e38 peak into `pno2` real?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Answer

Silence came from what the tool passed to the engine, not from a missing part of the engine.

| Cause | Evidence | Tag |
|---|---|---|
| A key at tick 0 is lost. Both the pad and the Farfisa segment start their notes at 0.0 s | Tiny Transistor, one note: at tick 1, 24 and 240 the host buffer is all zero; at tick 1,200, 2,400 and 4,800 it sounds (peak 0.0379). Oo Pad Whl with its sample at tick 0 is all zero too | EMPIRICAL (run); the threshold lies between tick 240 and 1,200, what the firmware is doing there is not traced |
| The piano needs its file twice. `--library` binds it on the ARM; `--npno` is the sample DSP's flash | Velvet Grand with `--library` alone: `smp` out 0. With `--npno` and `NS4_LLE_IIR_ACCEL=1`: `smp` out peak 0.198, host peak 0.106 | EMPIRICAL (run) |
| The piano's post stage is silent without the IIR accelerator (OQ95) | with `NS4_LLE_IIR_ACCEL=0` the piano reaches the host only through `--smp-bus-tap` | EMPIRICAL (run); D1768 makes the accelerator the default of `lle_engine_run` |
| The tool booted the image directory's EEPROM, not the segment's program | `hw_compare.py` had no per-segment EEPROM | VERIFIED (code) |

With a program EEPROM, `--keep-boot-ports`, `--volume 127`, `--fx-routing firmware` and a key after tick 12,000, the Farfisa (host RMS 0.012) and the pad (0.0048 without its sample, 0.0075 with a choir sample) sound on `main`.

## 2. The 3.4e38 peak

Not reproduced. Oo Pad Whl with and without `--sample`, with `--keep-boot-ports` and with a replayed boot log (`tools/arm_bulk_tables.py capture --eeprom`), gives a `pno2` block peak of 0.584 to 0.587. The two boot paths give the same host peak (0.041588) and RMS (0.007544) with the same sample. The sample of the earlier run is not recorded, so a fault that depends on that file is not excluded.

## 3. What the tool does now

`tools/hw_compare.py` builds `<workdir>/<segment>/lle_img` with the segment's program, takes the sound files the segment names in its `lle` block from the backup, adds the flags above, starts the engine 0.5 s before the clip and cuts that lead off. The pedal is now sent as CC 64 (0, 64 or 127). `lle.wav` is reused only when the command line is unchanged.

The sound entries are the ones `ns4 render-patch` prints for the program (`Sounds:` line): Velvet Grand piano A; Oo Pad Whl synth B `Men+Boys Oo Soft_SI`.

## 4. Renders through the tool

`tools/hw_compare.render_lle` on the four segments (OS v1.66, SHARC tier `uop`), RMS of the scored window of the 48 kHz render. Levels are not compared with the clip.

| Segment | Peak | Window RMS | Non-zero samples in the window |
|---|---:|---:|---:|
| piano_chord | 0.136 | 0.0137 | 100 % |
| lead_note | 0.041 | 0.0128 | 100 % |
| pad_chord | 0.084 | 0.0178 | 100 % |
| farfisa_chord | 0.064 | 0.0196 | 100 % |

## Implications

- A silent LLE render is a setup question first: program, sound files, and whether the key came after the boot settled.
- Any other harness that sends a key at tick 0 can read silence.

## Follow-ups

- Score the four LLE rows against the clip. The demo video is not available in this environment, so no score was made here.
- Trace what makes a key before tick 1,200 disappear.
