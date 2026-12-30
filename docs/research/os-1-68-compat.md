# OS v1.68 compatibility: programs, `Soft+Treble` (`OQ44`) and remaining diffs

- **Checked:** 2026-12-29
- **Sources:** local vendor files in `.reference/` (not committed): `Update Nord Stage 4 OS v1.66.exe` (via `target/fw_unpacked_v166/`, unpacked from container `5fd75f195e3671be`), `Update Nord Stage 4 OS v1.68.zip` (container sha256 prefix `6f7d06302552c6e2`, unpacked into `target/fw_unpacked_v168/` with `ns4 inspect --verify --unpack`, all 6 segment checksums OK), `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (`meta.xml`: `product_version="166"`, `product_build="2934"`), four forum `.ns4p` files (`NORDFORUM/*.ns4p`, 868 B each, schema `0x139`, OS version unknown). Prior notes not repeated here: [os-1-68-vs-1-66](os-1-68-vs-1-66.md), [arm-probe-scripts-v168](arm-probe-scripts-v168.md), [piano-timbre-gain](piano-timbre-gain.md) s9, [web-hardware-answers](web-hardware-answers.md) row 7.
- **Question:** (1) Do programs and banks saved by OS v1.68 open the same in this project (schema ids, new fields)? (2) What is the `Soft+Treble` piano timbre option, and does the stored `Edt_Pno_kEq` range or order change (OQ44)? (3) What else changed in files, menus and sound between v1.66 and v1.68?

Only sizes, offsets, addresses, counts and string labels are recorded here; no firmware bytes or disassembly listings (D20, D128).

## 1. Programs and banks saved by OS v1.68 (question 1)

| Check | Result | Tag |
|---|---|---|
| Full edit parameter registry (`arm_boot.py registry`) | Both v1.66 and v1.68 register **422** edit parameters (`id` `0x1..0x1bc`). The CSV outputs are **byte-identical** (`diff lines: 0`): same ids, domains, names, min, max, default and serialization widths. | VERIFIED (`tools/arm_boot.py registry` on both unpacked images, diffed with Python `difflib`) |
| `Edt_Pno_kEq` registry row | Identical in both images: `274,0x15c,0xf,Edt_Pno_kEq,0,7,0,1;4;0` (range `0..7`, default `0`). | VERIFIED (same CSV diff) |
| Full `bank0_CODE.bin` NUL-terminated ASCII strings (length >= 5) | Only in v1.66: none. Only in v1.68: `Soft+Treble`. No `Edt_*` or `Buffer_k*` name was added or removed. | VERIFIED (regex `[ -~]{5,}\x00` set diff over full `bank0_CODE.bin`) |
| Local `.ns4p` / `.ns4b` files saved by OS v1.68 | **None available.** The factory restore archive reports `product_version="166"` in `meta.xml`. The four `NORDFORUM/*.ns4p` files (868 B) carry schema id `0x139` (313), the same as v1.66 factory programs, but `.ns4p` CBIN headers contain no OS version field so their saving OS cannot be established. | VERIFIED (zip `meta.xml` read and CBIN header dump) |

**What could not be determined:** No `.ns4p` or `.ns4b` confirmed saved by OS v1.68 exists locally, so end-to-end opening of a real v1.68 save was not run. The firmware edit registry and schema-id counts ([os-1-68-vs-1-66](os-1-68-vs-1-66.md) s5) show no new field, renamed field or changed range.

## 2. `Soft+Treble` and `Edt_Pno_kEq` (question 2, OQ44)

`Soft+Treble` is **not** a new option and does **not** change the stored `Edt_Pno_kEq` value range or order. It fixes the v1.66 Clavinet timbre pop-up list bug documented in [piano-timbre-gain](piano-timbre-gain.md) s9 (where only 4 of the 8 names were populated, shifted by 4).

| Image | Builder pool / code | Struct count | Ordered list entries (`[r3 + 0x04 + 4*i]`) | Tag |
|---|---|---|---|---|
| v1.66 | list setup `0xC0194F98..0xC0194FD4`, literal pool `0xC0194BDC..0xC0194BE8` | **4** | `0: Brilliant`, `1: Soft+Brill`, `2: Treb+Brill`, `3: Soft+Trb+Brill` | VERIFIED (Capstone ARM decode of `bank0_CODE.bin`) |
| v1.68 | list setup `0xC0194C38..0xC0194C98`, literal pool `0xC0194878..0xC0194890` | **8** | `0: None`, `1: Soft`, `2: Treble`, `3: Soft+Treble`, `4: Brilliant`, `5: Soft+Brill`, `6: Treb+Brill`, `7: Soft+Trb+Brill` | VERIFIED (Capstone ARM decode of `bank0_CODE.bin`) |

- **`Soft+Treble`** is Clavinet `Edt_Pno_kEq` value **`3`** (rocker mask `1 | 2` = Soft + Treble), matching the LED table in [piano-timbre-gain](piano-timbre-gain.md) s9 and the Nord Stage 4 v1.68 release notes ("minor inaccuracies with the Clavinet Timbre hints").
- The Electric Piano timbre list immediately following it is unchanged in v1.68 (count 6: `None`, `Soft`, `Mid`, `Bright`, `Dyno1`, `Dyno2`). VERIFIED (`tools/os_compat_diff.py list`, `0xC0194C9C..0xC0194D10`).
- All piano timbre ROM tables are byte-identical in v1.68:
  - 27 filter ROM rows (5,940 B): v1.66 `0x2AE850`, v1.68 `0x2AEBB8` (`+0x368`).
  - Level table `G` (244 B): `0x2A1A08` vs `0x2A1D70` (`+0x368`).
  - Stroke position table (44 B): `0x2A1D5C` vs `0x2A20C4` (`+0x368`).
  - Gain tables `S`, `T1`, `T2` (`0x1600` B each): `0x2A1D94`/`0x2A3394`/`0x2A4994` vs `0x2A20FC`/`0x2A36FC`/`0x2A4CFC` (`+0x368`).
  - All six tables compare `identical=True`. VERIFIED (`tools/os_compat_diff.py roms`).

## 3. Other differences in files, menus and sound (question 3)

Building on [os-1-68-vs-1-66](os-1-68-vs-1-66.md) (which already established byte-identical DSP images, `+0x3A0` shift, and ARM0 boot parity) and [arm-probe-scripts-v168](arm-probe-scripts-v168.md):

| Item | Result | Tag |
|---|---|---|
| `bank0_ARM0.bin` 3-byte diff (offsets `0x2CC`, `0x2D4`, `0x2DC`) | All three are `ldr pc, [pc, #-4]` trampoline target addresses shifted by exactly `+0x4C`: `0xC0069F08 -> 0xC0069F54`, `0xC0069E90 -> 0xC0069EDC`, `0xC0069E18 -> 0xC0069E64`. | VERIFIED (word diff on `bank0_ARM0.bin`) |
| `bank0_SRAM.bin` 54 differing words (100 bytes) | **All 54** are relocated code/data pointers in `0xC0000000..0xC0600000` (`non_ptr: []`). Deltas: `+0x3A8` (21), `+0x54` (11), `+0x3A0` (10), `+0x368` (4), `+0x48` (4), `+0x4C` (3), `+0x370` (1). No initialised non-pointer parameter changed. | VERIFIED (word diff on `bank0_SRAM.bin`) |
| `arm_boot.py layer` diff (109 vs 110 subscribed ids) | **Harness bug, not an OS difference.** `tools/arm_boot.py::subscribed_ids` defaults to `limit=0x400`, which reads past the subscription bitmap into `layer + 0xD0` (bit range `0x360..0x37F`). That word is a **vtable pointer**: `0xC027AE08` in v1.66 vs `0xC027B170` (`+0x368`) in v1.68. Below `+0xC8` (`limit=0x320`), both images subscribe to the exact same **77** ids (last id `0x265`; `+0xC0` and `+0xC4` are `0`). `+0xC8` and `+0xCC` are heap pointers (`0x900358e0`, `0x900364e0`), identical in both runs. | VERIFIED (`arm_boot.py` Unicorn run on both images) |
| Menus / strings | Full `bank0_CODE.bin` NUL-terminated string diff (length >= 5) finds only `Soft+Treble` added and nothing removed. The set diff cannot show short labels or lists recomposed from existing strings (the Clavinet list was one), so other menu changes are not ruled out. | VERIFIED (full string set diff) |
| Sound / official v1.68 release notes | The Nord Stage 4 v1.68 release notes (2026-11-26, [web-hardware-answers](web-hardware-answers.md)) list three items: (a) Clavinet Timbre hints (verified above), (b) Amp Sim/EQ wrong Level/Drive after boot, and (c) Sample player stability over USB. All five SHARC DSP images are byte-identical ([os-1-68-vs-1-66](os-1-68-vs-1-66.md) s3), so (b) and (c) are ARM-side fixes only. The exact ARM code diffs for (b) and (c) were **not** traced line-by-line (note: `arm-probe-scripts-v168.md` s3 already reports that the SY1SY2 voice update function `0xC01E00AC` was recompiled with no matching masked windows). | EMPIRICAL (release notes + prior image checks); exact ARM diff not determined |

## Reproducing the checks

The two directories come from `cargo run --release -p nord-core --bin ns4 -- inspect <container> --verify --unpack target/fw_unpacked_v16x`. The containers are at file offset `0x79CB30` (v1.66) and `0x79C330` (v1.68) of the updater `.exe` ([os-1-68-vs-1-66](os-1-68-vs-1-66.md) s1). Tool tests: `tools/tests/test_os_compat_diff.py`. Rerun 2026-12-30 on Linux: every `VERIFIED` result of sections 2 and 3, the registry diff and `meta.xml` matched; the forum files were not available.

```bash
A=target/fw_unpacked_v166 B=target/fw_unpacked_v168

# s1: edit parameter registry (no output from cmp: identical), string set, meta.xml, CBIN header
for d in $A $B; do uv run --with unicorn --with capstone python tools/arm_boot.py registry $d/bank0_CODE.bin $d/bank0_SRAM.bin --csv $d/registry.csv; done
cmp $A/registry.csv $B/registry.csv
python tools/os_compat_diff.py strings $A $B
python -I -c "import zipfile,sys; print(zipfile.ZipFile(sys.argv[1]).read('meta.xml').decode())" "<factory>.ns4b"
python tools/ns4_inspect.py <program>.ns4p

# s2: list setups (count, then entry: name) and ROM tables
uv run --with capstone python tools/os_compat_diff.py list $A 0xC0194F98 0xC0194FD4   # Clavinet, v1.66
uv run --with capstone python tools/os_compat_diff.py list $B 0xC0194C38 0xC0194C98   # Clavinet, v1.68
uv run --with capstone python tools/os_compat_diff.py list $B 0xC0194C9C 0xC0194D10   # Electric Piano, v1.68
python tools/os_compat_diff.py roms $A $B

# s3: ARM0 and SRAM words; organ layer ids with limit 0x320 (77) and 0x400 (109 / 110)
python tools/os_compat_diff.py words $A $B
for d in $A $B; do uv run --with unicorn --with capstone python tools/os_compat_diff.py layer $d; done
```

## Implications

- This project's `.ns4p` / `.ns4l` / `.ns4y` / `.ns4n` / `.ns4o` / `.ns4t` decoders, `Edt_Pno_kEq` mapping (`0..7`), piano timbre gain/filter ROM tables and SHARC DSP models are expected to be compatible with OS v1.68 with **no product code change** (no v1.68 save was opened).
- The previously unexplained `bank0_ARM0` 3-byte diff, `bank0_SRAM` 100-byte diff and `arm_boot.py layer` 109-vs-110 diff are all closed.
- Only one open item remains on OQ44: opening a real `.ns4p` / `.ns4b` file confirmed saved by OS v1.68 hardware (none local).

## Follow-ups

- Fix `tools/arm_boot.py::subscribed_ids` default `limit` so it stops before `layer + 0xC8` (tracked as a `todo` bean).
- Keep the OQ44 hardware save capture check open until a confirmed v1.68 `.ns4p` or `.ns4b` is available.
