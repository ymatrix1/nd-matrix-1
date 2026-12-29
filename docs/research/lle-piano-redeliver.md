# LLE: piano Timbre and Dyn Comp were not applied after the stand-in bind

- **Checked date:** 2026-12-27.
- **Sources (local, never committed):** OS v1.66 ARM images; factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, program A:28 Boxxx (piano layer A: EP8 Nefertiti XL, Timbre Soft, Dyn Comp 1, Touch Heavy) and variants made with `ns4 convert --template`; `lle_engine_run`; `ns4 render-patch`. Numbers only.
- **Question:** why did the LLE piano rise about 10 dB more than the native core from velocity 30 to 127?

## 1. Causes

| # | Finding | Tag |
|---|---|---|
| 1 | The `kEq` listener (`0xC011EC2C`) looks the program's piano `(type, id)` up in the library's sound directory (`0xC0244520`) before it asks for the piano family (`0xC00B281C`). The Rust boot has no storage, the lookup returns 1 and the generic modes are taken. | VERIFIED (ARM harness, lookup forced: modes `0x13`, `0x14`, `0x15` for `kEq` 1 to 3 on EP8; unforced: `0x10` to `0x12`) |
| 2 | Generic Soft `0x10` writes the gain word -6.02 dB at velocity 30 and 64, -4.52 at 100, -1.20 at 127. Electric Soft `0x13` writes unity. | VERIFIED (ARM messages, DM `0x9252D`) |
| 3 | After the recall the core byte `+0x20` reads 1 (Dyn Comp Off) on a program that stores Dyn Comp 1. Dispatching the stored value in Q16.16 sets 2. Why the recall leaves it Off is not traced. | VERIFIED (read before and after the dispatch) |
| 4 | With Timbre Off and Dyn Comp Off the velocity steps of the LLE and the native core were already equal (10.4, 6.3, 3.2 dB, note 72), so the level law was not at fault. | EMPIRICAL (one note) |

## 2. Fix

`nord_lle::piano_redeliver`, run by `Arm0::bind_piano`: it lends the directory one entry for the bound sound, dispatches the stored `kEq` and Dyn Comp, and restores the directory. OS v1.66 only.

## 3. Result

Piano only, FX off, level of the first 0.5 s, velocity 30 / 64 / 100 / 127 (steps and range in dB).

| Note | Render | 30 to 64 | 64 to 100 | 100 to 127 | Range |
|---|---|---|---|---|---|
| 72 | LLE before | 10.4 | 7.5 | 6.0 | 24.0 |
| 72 | LLE after | 8.6 | 4.5 | 1.8 | 14.9 |
| 72 | native default | 8.6 | 4.4 | 1.6 | 14.6 |
| 60 | LLE before | 10.4 | 9.1 | 6.7 | 26.2 |
| 60 | LLE after | 8.6 | 6.1 | 2.6 | 17.3 |
| 60 | native default | 8.6 | 6.1 | 2.5 | 17.1 |

```bash
lle_engine_run --dir WORLD --ticks 30000 --runs 1 --note-on 1500:72:V --note-off 27000:72 \
    --keep-boot-ports --volume 127 --master-clock --fx-routing firmware --fx-reverb off \
    --library EP8.npno --library-layer A --library-bind-after 200 --npno EP8.npno --wav OUT.wav
```

## Implications

- LLE piano levels measured before this change on programs with Soft, Mid or Bright, or with Dyn Comp on, used the wrong settings. The censuses and parity tables were not re-run.
- That the instrument finds its own piano in the directory, and applies the stored Dyn Comp, is ASSUMED: no hardware check.

## Follow-ups

1. A program change after the bind takes the generic mode and Dyn Comp Off again.
2. Acoustic / Soft Release / String Res (`0x157`) may be lost the same way: not checked.
3. Trace why the recall leaves Dyn Comp Off.
