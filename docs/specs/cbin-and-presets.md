# Clavia Binary (`CBIN`), Backup (`.ns4b`), and Firmware Container Specification

## 1. Scope

Defines the binary file formats used by the Nord Stage 4 (`product_id=46`) for programs, engine presets, system settings, factory/user backups (`.ns4b`), and OS firmware updates (`Update Nord Stage 4 OS v1.66`).

Implemented in [`crates/nord-core/src/cbin/`](../../crates/nord-core/src/cbin/mod.rs), [`crates/nord-core/src/firmware/`](../../crates/nord-core/src/firmware/mod.rs), and [`tools/ns4_inspect.py`](../../tools/ns4_inspect.py).

---

## 2. Backup Container (`.ns4b`)

A `.ns4b` archive is a standard PKZIP (`50 4B 03 04`) archive containing a root `meta.xml` manifest and categorized folders:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<backup file_version="1" backup_format_version="1" product_id="46" product_version="166" product_build="2934" product_content_version="0" manager_version="918" manager_build="1444"/>
```

#### 2.1 Manifest Parsing Robustness
The manifest parser in [`crates/nord-core/src/cbin/manifest.rs`](../../crates/nord-core/src/cbin/manifest.rs) (`BackupManifest::parse_xml`):
- Requires the root `<backup ...>` element tag, rejecting non-manifest XML documents.
- Supports both double-quoted (`"46"`) and single-quoted (`'46'`) attribute values.
- Permits arbitrary whitespace around assignment operators (e.g. `product_id = '46'`).
- Validates that all integer attributes are non-negative decimal strings and that quote delimiters are strictly matched.

#### 2.2 Bitstream Reader and Writer Invariants
The bit-level streaming codecs in [`crates/nord-core/src/cbin/bitstream.rs`](../../crates/nord-core/src/cbin/bitstream.rs) (`BitReader`, `BitWriter`):
- Use checked arithmetic (`checked_add`, `checked_mul`) for all bit-offset calculations to guarantee immunity against integer overflow on 32-bit and 64-bit architectures.
- Validate cursor seeks (`set_bit_pos(pos)`) against the total bit length of the payload, returning `CbinError::BitstreamError` if `pos > total_bits`.
- Guard reads (`read_bits(count)`) and writes (`write_bits(value, count)`) against buffer overruns and enforce the 32-bit word boundary limit (`count <= 32`).

#### 2.3 Sound Manager Bundles (`.ns4pbundle` and other instruments)

Nord Sound Manager ships sound banks as **bundles**: one file holding programs plus the pianos and samples they use. EMPIRICAL (2026-12-03, two bundles from the Nord website, opened with Python `zipfile` and `ns4 backup`): a bundle is the same container as a backup, a PKZIP archive with every entry `ZIP_STORED` (method `0`), no archive comment, and a root `meta.xml`. The manifest root is `<bundle>`, not `<backup>`, and lists each program with the entries it needs:

```xml
<bundle version="1" product="42" product_version="200" content_version="0" source="-1">
  <file name="Program/Bank I/Utility Stage.np4p" depCnt="2" dep0="Piano/Electric/EP1 Deep Timbre Lrg 6.0.npno" dep1="Samp Lib/Samp Lib/StudioStrings Leg Vib_KH 3.0.nsmp3"/>
</bundle>
```

| Bundle | `product` | Entries | Layout |
|---|---:|---:|---|
| `Ondre J Signature EPs Bundle.np4pbundle` (Nord Piano 4) | 42 | 18 | `Program/Bank I/*.np4p`, `Piano/Electric/*.npno`, `Samp Lib/Samp Lib/*.nsmp3`, `meta.xml` |
| `Parris_Bowens_..._52_MB.nw2pbundle` (Nord Wave 2) | 44 | 40 | `Program/Bank O/*.nw2p` (`depCnt="0"`), `meta.xml` |

| Extension | Instrument | What the GUI lists from it |
|---|---|---|
| `.ns4pbundle` | Nord Stage 4 | `.ns4p` programs, `.npno` pianos, `.nsmp4` samples |
| `.ns3fb` | Nord Stage 3 | `.npno` pianos |
| `.np4pbundle`, `.np5pbundle` | Nord Piano 4 / 5 | `.npno` pianos |
| `.ne6pbundle` | Nord Electro 6 | `.npno` pianos |
| `.ng2pbundle` | Nord Grand 2 | `.npno` pianos |
| `.nw2pbundle` | Nord Wave 2 | nothing yet (`.nw2p` programs) |

The GUI opens every extension above like a `.ns4b` (`nord-gui/src/file_picker.rs` `LIBRARY_EXTS`: file dialog, drag and drop, Settings window, command line) and lists entries by extension, so the folder names and the `<bundle>` root need no special case; `read_manifest` fails on `<bundle>` and the library shows no version line. A bundle added next to an open backup merges like a second backup (`library/banks.rs`). Tests: `library/bundle_tests.rs`, `file_picker.rs` `nord_bundles_open_as_libraries_and_single_files_do_not`.

#### 2.4 Single files (drop and file dialog)

`nord-gui/src/file_picker.rs` `LOOSE_EXTS` (`ns4p`, `ns4l`, `ns4y`, `ns4o`, `ns4n`, `ns4t`, `npno`, `sfz`, `nsmp4`) open without a library. A dropped file and a picked one take the same path (`modern_ui/drop.rs` `open_loose_file`). A program file named on the app's command line does not go through that function: `nord-gui/src/startup_files.rs` hands it straight to `BackupLibraryState::open_cbin_file` (`library/loose_file.rs`), after the backups, so its sounds resolve against them. In all three, a CBIN file then goes by its header tag, not its extension (`library/loose_file.rs`).

| Tag | Effect |
|---|---|
| `ns4p`, `ns4l` | Becomes the running program, named after the file. A `.ns4l` does not go into a Live slot. |
| `ns4o`, `ns4n`, `ns4y` | Loads into its whole section (undoable); the other sections stay. |
| `ns4t` | The system, sound and output settings are applied (below); the app says that pedal and MIDI settings are not loaded. |

Piano and sample names resolve against the open banks; a missing one raises `Piano not found` / `Sample not found`, as for a backup entry. A file that does not parse changes nothing and is reported by name. Tests: `library/loose_file_tests.rs`, `modern_ui/drop.rs`, `modern_ui/overlays/mod.rs`, `file_picker.rs`.

ASSUMED: `.ns4pbundle` uses the same `Program/`, `Piano/` and `Samp Lib/` layout with `.ns4p` and `.nsmp4` entries (the Stage 4 bundles at hand are 0.7 to 1.3 GB and were not opened in this check); confirm by opening one in the GUI. Not supported: programs of other instruments (`.np4p`, `.nw2p`, `.ns3f`, ...) and Sample Library 3 (`.nsmp3`) entries, whose formats this project does not decode.

### Archive Directory Structure (Factory Restore RevK v1.66)

| Directory | Extension | Count | Exact Size (Bytes) | Description |
|---|---|---:|---:|---|
| `Program/Bank A..F/` | `.ns4p` | 384 | `868` | Full 7-layer Stage 4 Programs (6 full banks x 64; header `bank_index` `0..5`, `location_index` `0..63`; banks G and H are empty user banks) |
| `Live/Bank 1/` | `.ns4l` | 8 | `868` | Live buffer slots (`Live 0.ns4l` .. `Live 7.ns4l`) |
| `Synth Preset/Bank 1..8/` | `.ns4y` | 384 | `541` | Single-layer Synth Engine + Synth FX presets |
| `Piano Preset/Bank 1..2/` | `.ns4n` | 96 | `195` | Single-layer Piano Engine + Piano FX presets |
| `Organ Preset/Bank 1..2/` | `.ns4o` | 64 | `183` | Single-layer Organ Engine + Organ FX presets |
| `Settings/Bank 1/` | `.ns4t` | 1 | `124` | Global system/pedal/MIDI settings (`Settings.ns4t`) |
| `Piano/*/` | `.npno` | 38 | Variable | Nord Piano Library v6+ compressed multisamples |
| `Sample/*/` | `.nsmp4` | 195 | Variable | Nord Sample Library 4 compressed sample banks |

---

## 3. Clavia Binary (`CBIN`) 48-Byte Header Specification

Every `.ns4p`, `.ns4l`, `.ns4y`, `.ns4n`, `.ns4o`, and `.ns4t` file begins with a fixed **48-byte (`0x30`) header** followed by a bit-packed payload (`+0x30..EOF`).

| Offset | Size | Endian | Field | Description |
|---|---|---|---|---|
| `0x00` | 4 B | ASCII | `magic` | Always `"CBIN"` (`43 42 49 4E`) |
| `0x04` | 4 B | `u32` LE | `format_version` | Container version (`1` = `01 00 00 00`) |
| `0x08` | 4 B | ASCII | `tag` | 4-char type tag: `"ns4p"`, `"ns4l"`, `"ns4y"`, `"ns4n"`, `"ns4o"`, `"ns4t"`, `"npno"`, `"nsmp"` |
| `0x0C` | 2 B | `u16` LE | `bank_index` | Zero-based bank index (`0` = Bank A / Bank 1) |
| `0x0E` | 2 B | `u16` LE | `location_index` | Zero-based program/preset index within the bank (`0..63`) |
| `0x10` | 4 B | `u32` LE | `category_id` | Category id. `.ns4p` programs: 18 distinct ids over the 384 factory programs, `1, 2, 3, 6, 7, 9, 11, 13, 23, 30, 40, 42, 44, 45, 46, 47, 49, 52` (VERIFIED, [synth-wave-categories](../research/synth-wave-categories.md) s5); by program names `1` Bass, `2` Brass, `3` tuned percussion, `6` lead, `7` Organ, `9` Piano, `11` Strings, `13` Choir, `23` EPiano, `40` Effects, `42` Guitar, `44` Synth Bass, `45` Synth, `46` Pad, `47` Wind solo, `49` Analog strings, `52` Synth brass (ASSUMED reading). It is **not** the index of the 26-name firmware category table (`0xC02BF3C8`); the mapping is open (OQ26). Other types: `0x00` None/Live, `0x2D` Synth (`.ns4y`) |
| `0x14` | 4 B | `u32` LE | `schema_id_le` | Payload schema version (matches big-endian repeat at `0x2E` in preset files; `.npno` and `.nsmp` hold another value, kept in `CbinHeader::schema_le`) |
| `0x18` | 4 B | `u32` LE | `checksum` | CRC-32 (IEEE, `zlib.crc32`) of the file bytes `0x2C..EOF`. `VERIFIED`: 937 of 937 CBIN files of the Factory Restore backup (`python tools/preset_check.py`, `ns4 preset-check`); [D51](../decisions/D051-cbin-checksum-is-crc-32-from-0x2c-preset-files-re-encode-by.md) |
| `0x1C` | 18 B | `[u8; 18]` | `reserved` | All zeros (`0x00`) in preset files |

| `0x2E` | 2 B | `u16` BE | `schema_id_be` | Big-endian repeat of `schema_id` (`0x0139` for `ns4p`/`ns4l`, `0x00D0` for `ns4y`, `0x00CD` for `ns4o`, `0x00CB` for `ns4n`, `0x006C` for `ns4t`) |
| `0x30` | `N` B | Bitstream | `payload` | Bit-packed preset state (`820` B for `ns4p`/`ns4l`, `493` B for `ns4y`, `147` B for `ns4n`, `135` B for `ns4o`, `76` B for `ns4t`) |

**`.npno` piano models:** `bank_index` is the piano **type** (`0` Grand, `1` Upright, `2` Electric, `3` Clav, `4` Digital, `5` Misc; the TYPE LED order and the `.ns4p` piano layer `category` field) and `location_index` is the position of the model inside its type on the hardware. VERIFIED on the 38 models of `Nord Stage 4 Factory Restore RevK v1.66.ns4b`: type equals the archive folder and positions run `0..N-1` without gaps per type (`python tools/npno_types.py <backup>`; [piano-types](../research/piano-types.md)).

### Schema ID Table

| File Type | Tag | Total File Size | Payload Size (`+0x30`) | `schema_id` (`+0x14` LE / `+0x2E` BE) |
|---|---|---:|---:|---|
| Program | `ns4p` | 868 B | 820 B | `0x0139` (313) |
| Live Slot | `ns4l` | 868 B | 820 B | `0x0139` (313) |
| Synth Preset | `ns4y` | 541 B | 493 B | `0x00D0` (208) |
| Piano Preset | `ns4n` | 195 B | 147 B | `0x00CB` (203) |
| Organ Preset | `ns4o` | 183 B | 135 B | `0x00CD` (205) |
| Settings | `ns4t` | 124 B | 76 B | `0x006C` (108) |

---

## 4. Bitstream Embedding Inside `.ns4p` / `.ns4l`

Empirical comparison between `Organ Preset/Bank 1/B3 Basic.ns4o` and `Live/Bank 1/Live 1.ns4l` (and factory `.ns4p` programs) shows that a full `.ns4p` program embeds the exact Organ, Piano, and Synth preset bitstreams:

1. **Global Program Header (`0x30..0x5C`, 45 bytes, tag `0x2C`):**
   - Split Zone enables, split note indices (`0..10 -> [36, 41, 48, 53, 60, 65, 72, 77, 84, 89, 96]`), crossfade widths (`Off`, `Small`, `Large`), and `MasterClockRate` (`30 + u8` BPM).
   - `SectionEnable_I` (`284..287`, 3b `[Org, Pno, Syn]`) and `SectionEnable_II` (`287..290`, 3b `[Org, Pno, Syn]`) combined with each section's per-layer enables to derive the 7-bit `scene_1_mask` and `scene_2_mask`.
2. **Organ Section (`0x5D..0xE3`, 135 bytes, tag `0x11`):**
   - Matches the 135-byte payload of `.ns4o` (`0x30..0xB7` of an `.ns4o` file):
   - Two `0x03` Organ Layer sub-blocks (bits `144..391` and `392..639`), Organ Level A/B `7b` morph parameters, Rotary 122 (`enabled`, `speed`, `drive`), `VibratoTypeB3` (`0..5 -> V1, C1, V2, C2, V3, C3`), and 1× shared `0x36` Organ FX block (bytes `80..135`).
3. **Piano Section (`0xE4..0x176`, 147 bytes, tag `0x0C`):**
   - Matches the 147-byte structure of `.ns4n`: two `0x0B` Piano Layer sub-blocks (bits `104..199` and `200..295`), Level A/B `7b` morphs, and 2× `0x36` Piano FX blocks (bytes `37..92` and `92..147`).
4. **Synth Section (`0x177..0x363`, 493 bytes, tag `0x1E`):**
   - Matches the 493-byte structure of `.ns4y`: Level/Pan A/B/C, three `0x32` Synth Layer blocks (bits `248`, `656`, `1064`, stride `408` bits), three `0x2F` Synth Sound blocks (bits `1472`, `1856`, `2240`, stride `384` bits), and 3× `0x36` Synth FX blocks (bytes `328..383`, `383..438`, `438..493`).

### 4.0 Settings (`.ns4t`)

Payload (76 B): block tag `0x42`, then the `Edt_Sys_*` fields of `Buffer_kSysCom` from bit 8 to 249, with the stored widths of the edit table ([settings-file](../research/settings-file.md)). A raw value above a field's maximum is negative (two's complement). `tools/ns4_settings.py` prints every field.

| Bits | Field | Applied |
|---|---|---|
| 15 (4b), 19 (8b) | Global Transpose, Fine Tune | yes |
| 27, 30, 33, 36 (3b) | Bus outputs Main, Sub I..III | yes |
| 156, 160 (4b) | Pedal Noise, String Res level (dB) | yes |
| 164 (2b), 191 (1b) | Tonewheel Mode, Click Level | yes |
| 168 (1b) | Organ Keyboard Trig Point (`0` Low, `1` High; EMPIRICAL) | yes |
| 176..184 (2b each) | Horn speed, horn acc, rotor speed, rotor acc | yes |
| 185 (3b) | Rotary Bass/Horn balance | yes (choice order ASSUMED) |
| 208 (1b), 209 + 4i | Output Routing Mode, Global output of the seven sources | yes |
| 39..155, 237..249 and others | MIDI, pedals, panel preferences | no |

A file with another schema than `0x6C`, another tag or another size is refused. The app applies them through the menu items (`nord-gui/src/library/settings_file.rs`): opening a `.ns4t`, or Settings, Library & Firmware, "Load global settings from the backup". `GlobalSettings::with_file` and `OutputRouting::with_file` are the same mapping for other hosts.

### 4.1 Hardware Bitstream & Morph Encoding (OS v1.66)

Implemented in [`crates/nord-core/src/cbin/presets.rs`](../../crates/nord-core/src/cbin/presets.rs) (`BitReader`, `BitWriter`, `ProgramDecoded`) and [`tools/ns4_inspect.py`](../../tools/ns4_inspect.py):

#### `4W+3` Morph Encoding (MSB-first)
Morphable parameters of bit width `W` occupy `4W + 3` bits:
- `base: W` bits (`0..=max_val`, where `max_val = (1 << W) - 1` or `8` for drawbars).
- `wheel_delta: W+1` bits, `aftertouch_delta: W+1` bits, `ctrl_pedal_delta: W+1` bits, each stored biased by `+max_val` (`zero = max_val`, i.e., `8` for `W=4` drawbars, `127` for `W=7`, `16383` for `W=14` Delay Rate; signed normalized delta = `(raw - max_val) / max_val`).

#### Global Program Header (`0x2C`, `45` Bytes)
- `0..8`: block tag `0x2C`.
- `8`: `split_enabled` (1b); `9..12`: `split_zone_enabled[0..3]` (3×1b).
- `12..24`: 3×4b split position settings `0..10` -> keys `[36, 41, 48, 53, 60, 65, 72, 77, 84, 89, 96]` (VERIFIED: firmware data `0xC02D8370`; the decode used a 10-entry table without 36 until 2026-11-14, [zone-key-ranges](../research/zone-key-ranges.md)).
- `24..30`: 3×2b crossfade width (`0=Off, 1=Small, 2=Large`).
- `35..43`: `MasterClockRate` (8b; BPM = `30 + val`).
- `43..45`: `MasterClockKbdSync` (read, `GlobalProgramDecoded::master_clock_kbd_sync`; `pack` keeps the stored bits); `45..47`: `FxSectionFocus` (not decoded). Value 2 restarts the Master Clock position on the first key after all keys were released; 0 and 1 did not in a four-key run ([pump-clock-boot-pools](../research/pump-clock-boot-pools.md)). Factory counts: 376 / 4 / 4 for 0 / 1 / 2.
- `47`, `48`, `49`: Compressor, Delay, Reverb GLOBAL (`Edt_Com_kEffects{Cmp,Dly,Rvb}Global`, 1b each; `cbin/program_flags.rs`, read and written). Bit 49 VERIFIED by firmware recall, 47 and 48 by the field order ([program-globals](../research/program-globals.md)). GROUP modes are not stored. There is **no master compressor field**: the firmware parameter table has none, and `GlobalProgramDecoded::master_compressor` always reads 0.
- Performance switches (read-only, `cbin/program_perf.rs`, VERIFIED by firmware recall, [program-performance](../research/program-performance.md)): organ PSTICK at organ section bit `76`; piano PSTICK at piano section bits `120`, `216`; Synth `KbdHoldEnableCommon` at synth section bit `207`; per Synth layer block `+66` PSTICK, `+67..71` pitch stick range index, `+134` KB Hold layer switch.
- `50..282`: the presets the sections were loaded from, read into `GlobalProgramDecoded::preset_refs` (`cbin/preset_refs.rs`; display data, no effect on the sound). Organ: position (10b) at `50`, name hash (32b) at `60`. Piano: position at `92`, hashes of layers A, B at `102`, `134`, layer counts (2b) at `166`, `168`. Synth: position at `170`, hashes A, B, C at `180`, `212`, `244`, layer counts at `276`, `278`, `280`. The hash is `nord_name_hash` of the preset name, `0` = none; the position is `bank * 64 + location` at the time of the Store and can be stale ([program-preset-refs](../research/program-preset-refs.md)).
- `294..312`: Per Program output bus (`Edt_Com_kAudioRoutingBus*`; `cbin/audio_routing.rs`, `GlobalProgramDecoded::audio_bus`, read and written, VERIFIED by firmware recall, [program-recall-fields](../research/program-recall-fields.md)): Organ `294` (2b), Rotary `296` (3b), Piano A `299` (2b), Piano B `301` (3b), Synth A `304` (2b), Synth B `306` (3b), Synth C `309` (3b). `0..3` = Main, Sub I..III; `4` = follow the left layer (Piano B, Synth B, C); Rotary `4`, `5` (default) = Auto.
- `290` Layer Scene, `291..293` Aux KB velocity curve, `293` Aux KB enable, `315` FX enable, `316` pedal tap, `317` pedal Layer Scene (`cbin/program_panel.rs`, `GlobalProgramDecoded::panel`; [program-recall-fields](../research/program-recall-fields.md)).
- `284..287`: `SectionEnable_I` (`bit2=Org, bit1=Pno, bit0=Syn`); `287..290`: `SectionEnable_II`.

#### Organ Block (`0x11`, `135` Bytes = 2×`0x03` + `0x36`)
- `0..8`: `0x11`; `8`: `focus_i` (0 A, 1 B); `9..11`: `enable_i[B:A]`; `11`: `focus_ii`; `12..14`: `enable_ii[B:A]`. Piano (`180`) has the same layout. Focus: `cbin/layer_focus.rs`, VERIFIED by firmware recall ([layer-focus](../research/layer-focus.md)); a focused layer that is off shows as the lowest layer that is on.
- `14..45`: `level_a` (`W=7` morph); `45..76`: `level_b` (`W=7` morph).
- `80`: `rotary_enabled` (1b); `81..83`: `leslie_speed` (`0|2=Stop, 1=Slow, 3=Fast`); `92..99`: `rotary_drive` (7b); `99..106`: `rotary_rotor_angle` (7b, `Edt_OrgCom_kLeslieRotorAngle`, ASSUMED from field order); `106..113`: `rotary_horn_angle` (7b, `Edt_OrgCom_kLeslieHornAngle`, ASSUMED); `115..119`: `rotary_stop_preset` (4b, `Edt_OrgCom_kLeslieStopPreset`, raw `0..=15`, hardware `0..=7`, ASSUMED); `119`: `rotary_mic_distance` (1b, `Edt_OrgCom_kLeslieMicDistance_revB`, ASSUMED); `122`: `rotary_stop_mode` (1b, `Edt_OrgCom_kEffectsLeslieStopMode`, ASSUMED); `130..133`: `VibratoTypeB3` (`0..5 -> V1, C1, V2, C2, V3, C3`). These five Leslie fields are decoded and round-tripped in `OrganPresetDecoded` only; they are not applied to the default engine sound until verified on firmware with D22 guard numbers.
- `0x03` Layers at bit `144` (A) and `392` (B): `+8..+12` `kb_zone` (4b, `Edt_Org_kKbZone`, 12 values, default 5; written by STORE, section 5.7, [morph-and-zones](morph-and-zones.md) section 6); `+12..+16` signed 4b `octave` (`-2..+2`); `+16` `sustain_enable` (1b, `Edt_Org_kSustainEnable`, A at `160`, B at `408`; VERIFIED through an ARM recall and applied at a program load, [organ-sustped](../research/organ-sustped.md)); `+17..+20` `model` (`0=B3, 1=Vox, 2=Farfisa, 3=Pipe1, 4=Pipe2, 5=B3 Bass`; 5 decodes to `B3` with `b3_bass_a` / `b3_bass_b` set and is written back as 5; `ns4_inspect.py` prints it as `B3` with `b3_bass: true`; before the sweep it fell into Pipe2, 4 factory programs use it, [program-coverage](../research/program-coverage.md)); `+40 + i*19` (`i=0..8`) drawbars (`W=4` morph, `max_val=8`); `+232` `vibrato_on`; `+233..+237` percussion `[on, third, fast, soft]`.
- Bytes `80..135`: `0x36` Organ FX chain.

#### Piano Block (`0x0C`, `147` Bytes = 2×`0x0B` + 2×`0x36`)
- `0..8`: `0x0C`; `9..11`: `enable_i[B:A]`; `12..14`: `enable_ii[B:A]`; `14..45`: `level_a` (`W=7` morph); `45..76`: `level_b` (`W=7` morph).
- `0x0B` Layers at bit `104` (A) and `200` (B): `+8..+12` `kb_zone` (4b, written by STORE); `+12..+16` signed 4b `octave`; `+18..+21` `category` (`0..5`: Grand, Upright, Electric, Clav, Digital, Misc); `+21..+26` `model_id`; `+28..+60` 32b `name_hash` (OS v1.66 `ARM0 @ 0x0a5a44` big-endian-chunk MurmurHash2 over the `.npno` stem); `+26..+28` `variation` (`Edt_Pno_kVariation`, 2b; no effect on the Clavinet D6 in OS v1.66, [piano-clav-variation](../research/piano-clav-variation.md)); `+60..+62` `acoustic_level` (`Edt_Pno_kAcoustic` 0..=3, default 1: `bit 1 = soft_release`, `bit 0 = string_res`, the naming is EMPIRICAL); `+62` `pedal_noise` (`Edt_Pno_kPedalNoise`); `+63..+65` `kb_touch` (`Edt_Pno_kKbdTouch`, `0=Heavy, 1=Medium, 2=Light`, default Medium; D99); `+65..+67` `unison`; `+67..+69` `dyn_comp`; `+69` reserved pad bit; `+70..+73` `timbre` (`0=Off, 1=Soft, 2=Mid, 3|6|7=Bright, 4=Dyno1, 5=Dyno2`). VERIFIED (positions) by the firmware program recall: `tools/arm_program_piano_fields.py` on OS v1.66 recalls 9/9 probed fields (`docs/research/data/piano-file-fields-recall.csv`, checked against `PianoPresetDecoded::unpack` for both layers by `piano_preset_layout::piano_file_fields_match_os_v166_arm_recall`), and earlier single-bit flips of Felt Upright reach the setters `0x155` (variation, bits `+26 / +27` give 2 / 1), `0x157` (`+60` 3, `+61` 0), `0x158` (`+62` 0), `0x159` (`+63..+64`), `0x15d` (`+65` 2), `0x15e` (`+67 / +68` 2 / 1) and `0x15c` (`+70 / +71 / +72` 4 / 2 / 1) with these values; the layout equals the `ns4decode` map; fixtures of 12 factory programs are pinned in `cbin/piano_preset_layout.rs` ([piano-touch-curves](../research/piano-touch-curves.md) s4). Before D99 the decoder read `variation`, `acoustic_level`, `pedal_noise` and `kb_touch` 2 to 10 bits late.
- Bytes `37..92` & `92..147`: `0x36` Piano FX chains A & B.

#### Synth Block (`0x1E`, `493` Bytes = 3×`0x32` + 3×`0x2F` + 3×`0x36`)
- `0..8`: `0x1E`; `8..10`: `focus_i` (2b, 0 A .. 2 C); `10..13`: `enable_i[C:B:A]`; `13..15`: `focus_ii`; `15..18`: `enable_ii[C:B:A]`.
- `18, 49, 80`: `level_{a,b,c}` (`W=7` morphs); `111, 142, 173`: `pan_{a,b,c}` (7b).
- `0x32` Layer blocks (`248, 656, 1064`, stride `408`), block-relative bits: `+8` `is_osc_mode` (1=Osc, 0=Sample); `+26..+58` 32b `sample_id` (`nord_name_hash` over `.nsmp4` stem); `+58..+62` `kb_zone` (4b, `Edt_Syn_kKbZone`, written by STORE); `+62..+66` `octave` (4b two's complement, `-2..+2`); `+72..+75` `vibrato_mode` (`0 none, 1 ON, 2 DLY, 3 WHL, 4 A.T., 5 PED`); `+77` `legato`; `+78` `mono`; `+79..+81` `voice_priority` (`0 none, 1 LO, 2 HI`); `+81..+88` `glide` (7b, panel `0..10` = `raw*10/127`); `+135` `arp_run`; `+138` `pattern_on`; `+88..+134` Extern settings and `+308..+370` CC VAL 1 / 2 (`cbin/program_extern.rs`, [program-recall-fields](../research/program-recall-fields.md)); `+136..+138` arp `mode` (2b: `0 Arp`, `1 Poly`, `2 Gate`), `+139` arp KB sync, `+140..+146` arp range (7b), `+171..+172` arp direction (2b: `0 UP`, `1 DOWN`, `2 UP/DOWN`, `3 RANDOM`), `+173` zig zag, `+174` Master Clock (`cbin/synth_arp.rs`, VERIFIED by ARM OS v1.66 program recall, `tools/arm_program_arp_fields.py`, `docs/research/data/synth-arp-fields-recall.csv`; value census over the 1152 factory layers with `tools/ns4_arp_modes.py`, research note section 8.4); `+175..+206` `arp_rate` (`W=7` morph; displayed tempo `R[v] / 2` of the firmware table, 16..1200 BPM, `synth/arp_rate.rs`, VERIFIED; `SynthLayerDecoded::arp_rate_raw` keeps the stored value, also the second value of a duplicate pair that the dial never writes); `+206..+210` pattern length (4b, steps = raw + 2), `+210` accent word, `+242` gate word, `+274` pan word (32b each, 16 two-bit steps, step 0 least significant; gate `E q Q .`, pan `C L R`; `cbin/synth_pattern.rs`, imported as the layer's custom pattern, see [synth-arp-patterns](../research/synth-arp-patterns.md)); `+306..+308` `unison` (`0..3`); `+372..+377` `vibrato_delay` (5b, `0.1 + 2.9*raw/29` s).
- `0x2F` Sound blocks (`1472, 1856, 2240`, stride `384`), block-relative bits: `+10..+12` `osc_type` (`0 ANALOG, 1 FM-H, 2 FM-I, 3 WAVE`); `+15..+18` `osc_category` (ANALOG: `PURE, SUB OSC, SYNC, SHAPE, SHAPE SINE, MULTI, SUPER, MISC`; WAVE: `BELLS/TINES, ACOUSTIC, DIGITAL, ORGAN, KEYS`; FM: letters); `+19..+25` `osc_wave` (6b, index inside the category; FM-H = ratio, FM-I = `raw-12`); `+25..+56` `osc_ctrl` (`W=7` morph); `+56..+63` `pitch_fine` (7b signed, cents); `+63..+69` `pitch_coarse` (6b signed, semitones); `+71/+78/+85` osc env A/D/R (`3×7b`); `+92..+99` `osc_env_amt` (7b signed, `/6` = panel `-10..10`) + `+99/+107/+115` wheel/A.T./pedal deltas (8b, stored `depth + 120`, decoded to `osc_env_amount_morph` = depth / 120, VERIFIED against the ARM cells of 10 layers, D206); `+123` `osc_env_to_pitch`; `+124` `osc_env_velocity`; `+125..+127` `kSmpDynamic` (2b, `0` Natural, `1` No Dyn, `2` Fast Atk, `3` both, ASSUMED; range `0..=3` VERIFIED, `arm-edit-params.csv` row 361; decoded into `SynthLayerRaw::smp_dynamic`, read only, the packer keeps the stored bits, D340); `+127..+129` `lfo_target` (`0 off, 1 OSC CTRL, 2 PITCH, 3 FILTER`); `+129..+132` `lfo_shape` (`0 triangle, 1 saw (ramp down), 2 inv saw (ramp up), 3 square, 4 S/H`); `+132` `lfo_mst_clk`; `+133..+164` `lfo_rate` (`W=7` morph, `LFO_RATE_HZ_TABLE`: `0.03 Hz..523 Hz`); `+164..+195` `lfo_amount` (`W=7` morph); `+195/+202/+209` amp ADR (`3×7b`, OS v1.66 curves `ENV_ATTACK_MS_TABLE` `0.5 ms..45 s`, `ENV_DECAY_MS_TABLE` `3 ms..43 s / 127=Hold`, release shares the decay table); `+216..+218` `amp_velocity` (`0..3`); `+218..+221` `filter_type` (`0 LP12, 1 LP24, 2 LPM, 3 LPHP, 4 BP, 5 HP`); `+221..+252` `filter_freq` (`W=7` morph, `FILTER_CUTOFF_HZ_TABLE`: `14 Hz..32 kHz`); `+252..+283` `filter_res` (`W=7` morph); `+283..+285` `kb_track`; `+285..+287` `filter_drive`; `+287..+318` `filter_env_amt` (`W=7` morph, **unipolar** `0..10`); `+318/+325/+332` filter ADR (`3×7b`, same curves as amp); `+339` `filter_velocity`; `+340` `filter_on`; `+341..+348` `vibrato_rate` (7b, `2 + 6*raw/127` Hz); `+348..+354` `vibrato_amount` (6b, `10*raw/50`).
- **Provenance (34 recalled fields VERIFIED; field order VERIFIED; remaining widths and absolute offsets EMPIRICAL):** The 34 fields in `docs/research/data/synth-file-fields-recall.csv` (9/9 runs each, max err 0, `tools/arm_program_synth_fields.py`, checked against `SynthPresetDecoded::unpack` by `cbin::synth_preset::tests::all_synth_file_field_offsets_match_firmware_recall`) are **VERIFIED** for offset, width, and sign on OS v1.66. `python tools/ns4_fw_order_check.py target/fw_unpacked/bank0_CODE.bin` checks field **names and relative order** only against the firmware `Buffer_kSynLay` / `Buffer_kSynSnd` name tables (0 problems); it does not read bit positions or widths from the firmware. For the remaining fields, widths and absolute offsets are EMPIRICAL (taken from the third-party ns4decode map, MIT, Randy 2024, converted with `bit = (byte-1)*8 + (bit-1) - 3000 - block_base`). Evidence: `python tools/ns4_crosscheck.py --program regressionTest.ns4p --csv regressionTest_synth.csv --corpus <factory>.ns4b` reports 75/75 fields equal to ns4decode's CSV for the regression program and 0 range violations over 1152 factory layers; `tools/ns4_bitscan.py` independently located the filter ADR (`+318`), osc ADR (`+71`), amp velocity (`+216`) and unison (`0x32 +306`) from the data alone; the firmware confirms the wave-name lists and their order (`docs/research/synth-0x2f-ns4decode-crosscheck.md`). Value scales for glide, vibrato, osc env amount and the unison cents are ASSUMED. Round trip stays lossless: `pack()` rewrites only the fields above and keeps every other bit from the raw payload.
- **Backup Hash Resolution (`backup.rs`, `engine.rs`, `nord-gui/src/library.rs`):** `nord_name_hash(stem)` and `Ns4BackupArchive::resolve_program_sounds(&prog)` auto-resolve Piano A/B `.npno` and Synth A/B/C `.nsmp4` banks from `.ns4b` archives when opening a `.ns4p` program (`find_piano_by_hash`, `find_sample_by_id`, `load_program_from_backup`).
- Bytes `328..383`, `383..438`, `438..493`: `0x36` Synth FX chains A, B, C.

#### Per-Layer FX Block (`0x36`, `55` Bytes = `440` Bits)
- `0..8`: `0x36`; `8`: `mod1_on`; `9`: `mod1_sync`; `10..41`: `mod1_rate` (`W=7` morph); `41..72`: `mod1_amt` (`W=7` morph); `72..76`: `mod1_type` (`0..11`: AutoPan Soft/Hard, Trem Soft/Hard, RingMod/St, A-Wah Cry/Env, Wah LFO/Pedal, Pump LFO/Pedal).
- `76`: `mod2_on`; `77..108`: `mod2_rate` (`W=7` morph); `108..139`: `mod2_amt` (`W=7` morph); `139..143`: `mod2_type` (`0..11`: Phaser I/II, Flanger St/Mono, Chorus Analog, Vibe St/Mono, Ensemble St/Mono, Spin Treble/Bass/Both).
- `143`: `amp_eq_on`; `144..151`, `151..158`, `158..165`: signed 7b EQ Treble/Mid/Bass (`* 0.25` dB, `-15..+15 dB`); `165..196`: `mid_freq` (`W=7` morph); `196..227`: `drive` (`W=7` morph); `408..417`: `amp_type_new`.
- `231`: `comp_on`; `232..239`: `comp_amt` (7b); `239`: `comp_fast`.
- `240`: `delay_on`; `241`: `delay_sync`; `242..301`: `delay_rate` (`W=14` morph, `zero=16383`); `301..332`: `delay_mix` (`W=7` morph); `332..334`: `delay_mode`; `334`: `ping_pong`; `335`: `fb_filter`; `336..367`: `delay_fb` (`W=7` morph); `367..371`: `fb_fx_type`.
- `371`: `reverb_on`; `372..403`: `reverb_amt` (`W=7` morph); `403..405`: `reverb_color`; `405..408`: `reverb_type` (`0..5`: Spring, Booth, Room, Stage, Hall, Cathedral).

> All decoded structs retain their original `raw_payload` bytes when packed back, guaranteeing bit-identical round-tripping for unedited fields and reserved firmware state.

### 4.2 CLI Patch Conversion & Inspection

```bash
# Convert a binary .ns4p program to human-readable JSON:
ns4 convert patch.ns4p --to-json patch.json

# Convert JSON back to a valid, checksummed .ns4p binary:
ns4 convert patch.json --to-ns4p patch.ns4p

# Inspect presets with decoded fields:
ns4 inspect patch.ns4p --json
python tools/ns4_inspect.py patch.ns4p --decode
```

`--to-ns4p` (`ProgramDecoded::import_cbin_file`, `cbin/program_switches.rs`) writes the stored switches that no section `pack` writes: the seven layer keyboard zones, the layer focus of both scenes, the three Synth SUSTPED bits, KB Hold, the pitch stick switches and ranges, and Master Clock Keyboard Sync. JSON holds only the modelled fields, so without a template every other stored bit is zero. `--template orig.ns4p` keeps them: only what differs between the template's decode and the JSON is written over the template, and an unedited export comes back byte-identical (tests in `cbin/program_switches.rs`). `scene_1_mask` and `scene_2_mask` are derived on decode from the section and layer enables; editing them in JSON changes nothing, edit the enables.

### 4.3 Engine export: `.ns4p` store and Live slots

Code: `engine/program_export.rs`, `cbin/program_file.rs`, `store_cli.rs`.

- `Stage4Engine::export_program(&base)`, `ProgramState::export_into` and `LiveSlots::export_slot(slot, &base)` patch the engine state onto a base `ProgramDecoded`. A field is written only when the engine value differs from what `apply_program` would derive from the base value, so `apply_program(base)` then `export_program(base)` returns `base` and unedited bytes stay identical (tests `unedited_export_equals_the_base_and_is_byte_identical`, `edits_survive_encode_parse_apply`).
- Program Transpose: Global block bit 30 is the enable and bits 31..34 the value (4-bit two's complement), VERIFIED by ARM recall ([program-transpose](../research/program-transpose.md)). Applied on load by default (owner OK 2026-12-22); `--legacy-program-transpose` ignores it.
- Mapped fields: tempo, split points / crossfades / zone enables, Organ model, drawbars, octave, percussion, rotary, layer levels with Wheel / A.T. / Ctrl Pedal deltas for all 7 layers, Piano category / timbre / touch / string resonance / pedal noise / soft release / unison / dynamic compression / octave, Synth octave. Not mapped (kept from the base): per-layer FX chains, deep Synth parameters, scene enables, transpose (bits known, kept from the base) and master compressor (no packed bit position is known), Organ vibrato / scanner, name and category.
- `ProgramDecoded::to_cbin_file_like(&template)` keeps the template header (format version, kind, bank, location, 18 reserved bytes) and its checksum when the payload is unchanged; otherwise the checksum is the CRC-32 of bytes `0x2C..` (`VERIFIED`, [D51](../decisions/D051-cbin-checksum-is-crc-32-from-0x2c-preset-files-re-encode-by.md); the earlier wrapping byte sum matched no factory file), identical to `to_cbin_file`. `to_live_cbin_file(slot)` writes kind `ns4l` with bank 0 and location = slot (`VERIFIED`: all 8 `Live/Bank 1/Live N.ns4l` headers of the Factory Restore archive have `bank_index 0`, `location_index N`, read with a header dump of the archive entries).
- `LiveSlots::import_program(slot, &prog, sample_rate)` loads a decoded program into a slot through a scratch engine. `LiveSlots::import_live_file` / `import_live_bytes` load an `.ns4l` back into the slot its header names (`location_index`, `0..7`; other kinds and out-of-range slots are refused; test `import_live_files_fill_the_slot_named_by_the_header`).

```bash
# Re-store a program through the engine (byte-identical without edits), optionally editing:
ns4 store-program base.ns4p out.ns4p [--tempo 97] [--bank N] [--loc N]
# Build the Live slots from programs ('-' = empty) and write live-1.ns4l .. live-8.ns4l:
ns4 export-live out_dir a.ns4p - c.ns4p
```

---

## 5. OS v1.66 Firmware Container Layout

The Windows updater (`Update Nord Stage 4 OS v1.66.exe`) embeds the firmware payload in PE Resource `RCDATA 101` (4,037,080 bytes = `0x3D99D8`).

### Top-Level Dual-Image Header (`0x0000..0x0020`)

| Offset | Size | Value (v1.66) | Meaning |
|---|---|---|---|
| `0x0000` | `u32` BE | `0x00000020` | Header size (`32` bytes) |
| `0x0004` | `u32` BE | `0x00368F86` | Image 0 (Main OS + DSP bundle) byte length (`3,575,686` bytes) |
| `0x0008` | `u32` BE | `0x00368FA6` | Image 1 (Boot/Updater OS) start offset (`0x20 + 0x368F86`) |
| `0x000C` | `u32` BE | `0x00070A32` | Image 1 byte length (`461,362` bytes; `0x368FA6 + 0x070A32 == 0x3D99D8`) |
| `0x0010` | 16 B | `0` | Zero padding |

### Image Segment Table (`+0x00` of each Image)

Each image begins with a 20-byte sub-header (`version` = `0x0064` = `100`, `segment_count` = `3` at `+0x10` BE), followed by three 44-byte (`0x2C`) segment descriptors:
1. **`SRAM`**: Target SRAM load address, size, and one's-complement checksum (uncompressed).
2. **`CODE`**: **LZO1X**-compressed ARM926EJ-S & SHARC executable memory image (`target_address = 0xC0000000`).
3. **`ARM0`**: Primary ARM host controller bootstrap/stub image (uncompressed).

Segment `data_offset` values are relative to each bank's base offset in the firmware container:
- **Bank 0 (Image 0):** relative to `header_size` (`0x0020`).
- **Bank 1 (Image 1):** relative to `image1_offset` (`header_size + image0_size`, `0x368FA6` in OS v1.66).

Within the decompressed `CODE` payload of Image 0 (and mirrored references in the container), the embedded Analog Devices SHARC DSP cores are indexed by their module tags:
- **`DSPF`** (`DSPFxCore1 L1 bl.0`): Effects & Piano Resonance DSP core.
- **`DSPO`** (`DSPOrg`): Organ Physical Modeling & Rotary Speaker DSP core.
- **`DSPS`** (`DSPSyn`): 3-Layer Nord Wave 2 Synth DSP core.

### 5.1 Clavia LZO1X Stream Compression (`CODE` Segments)

The `CODE` segments inside OS firmware images are compressed using standard **LZO1X** (`crates/nord-core/src/firmware/lz.rs`), verified bit-exact against both OS v1.66 banks:
- **Bank 0 `CODE`:** `0x358D45` compressed bytes &rarr; `5,499,504` (`0x53EA70`) decompressed bytes, checksum `0xDE902503` (`OK`).
- **Bank 1 `CODE`:** `0x0642D1` compressed bytes &rarr; `798,912` (`0x0C30C0`) decompressed bytes, checksum `0xFBB813F8` (`OK`).

#### LZO1X Token Encoding Summary
- **First byte (`t > 17`):** Initial literal run of `t - 17` bytes at stream start.
- **`0..15` (`M1` / literal run):** `t == 0` encodes an extended literal run (`18 + sum(0xFF * 255) + next_nonzero` bytes; e.g. `00 1B` = `18 + 27 = 45` bytes for the ARM926EJ-S exception vectors + constant pool header); `1..=15` encodes a short M1 back-reference when preceded by a match, or a `3 + t` literal run otherwise.
- **`16..31` (`M4` / EOF):** `length = (t & 7)` (extended if `0`), `offset = 16384 + ((t & 8) << 11) + ((le16 >> 2) & 0x3FFF)`; `offset == 16384` (`11 00 00`) marks end-of-stream.
- **`32..63` (`M3`):** `length = (t & 31)` (extended if `0`) `+ 2`, `offset = 1 + ((le16 >> 2) & 0x3FFF)`.
- **`64..255` (`M2`):** `length = ((t >> 5) - 1)`, `offset = 1 + ((t >> 2) & 7) + (next_byte << 3)` (`1..=2048` bytes).
- **Trailing literal nibble:** The low 2 bits (`last & 0x03`) of the two-byte match operand supply `0..=3` trailing literal bytes after every M2/M3/M4 match; an M2 match uses `last = next_byte` in the same way? Specifically, `t & 0x03` of the first M2 byte (`byte0 & 3`) gives trailing literals, whereas M3/M4 use the low 2 bits of the 16-bit LE operand's low byte (`op0 & 3`).

#### Checksum Algorithm
Each segment descriptor stores a 32-bit one's-complement byte checksum:
```text
checksum = 0xFFFFFFFF - (sum(segment_bytes) & 0xFFFFFFFF)
```
For uncompressed segments (`SRAM`, `ARM0`), the checksum matches the raw file segment payload. For compressed segments (`CODE`), the checksum is computed over the fully decompressed memory image at runtime (`target_address = 0xC0000000`).

#### Rust API (`crates/nord-core/src/firmware/lz.rs`) & CLI
- `calculate_checksum(bytes: &[u8]) -> u32`
- `decompress_clavia_lz(input: &[u8], max_output_size: usize) -> Result<Vec<u8>, String>`
- `compress_clavia_lz(input: &[u8]) -> Vec<u8>`
- `FirmwareContainer::bank_base(&self, bank: u8) -> Result<usize, String>`
- `FirmwareContainer::extract_segment(&self, bank: u8, name: &str, raw: &[u8]) -> Result<Vec<u8>, String>`
- `FirmwareSegment::extract_payload(&self, raw: &[u8]) -> Result<Vec<u8>, String>` (Bank 0 base `0x20`)
- `FirmwareSegment::extract_payload_from(&self, bank_base: usize, raw: &[u8]) -> Result<Vec<u8>, String>`
- `FirmwareSegment::verify_checksum(&self, payload: &[u8]) -> bool`
- `FirmwareContainer::segment(&self, name: &str) -> Option<&FirmwareSegment>`
- `FirmwareContainer::segment_in_bank(&self, bank: u8, name: &str) -> Option<&FirmwareSegment>`
- `DspEngineType` (`Organ`, `Synth`, `Effects`, `Routing`, `CoreIdentifier`)
- `DspPartition` (full partition descriptors with engine categorization)
- CLI: `ns4 inspect <fw_bin> --verify --unpack <out_dir>` verifies every segment's checksum and extracts `bank{0,1}_{SRAM,CODE,ARM0}.bin`.

### 5.2 Nord Piano (`.npno`) Binary Specification & `CNSP` Fixed-LPC Audio Codec

Nord Piano files (`.npno`) store multisampled acoustic, electric, clavinet, harpsichord, and digital pianos inside a 48-byte `CBIN` container header (`kind = "npno"`), documented in full in [nsmp4-and-npno-cnsp-codec.md](../research/nsmp4-and-npno-cnsp-codec.md).

#### Layout of `.npno` Header & Tables
- `0x0000..0x0030`: 48-byte `CBIN` container header (`tag = "npno"`).
- `0x002C..0x0030`: `CNSP` sub-header base (`CNSP` offset base = `0x2C`).
- `0x0048..0x0068`: Short instrument name (ASCII, 32 bytes); `0x0068..0x0088`: Long instrument name (ASCII, 32 bytes); `0x0088..0x00A8`: Variant / model label (ASCII, 32 bytes, NUL-padded; VERIFIED encoding/offset: 38/38 factory `.npno` files are valid NUL-padded ASCII with 0 non-ASCII and 0 non-zero bytes after first NUL — 30 non-empty, 8 empty — parsed as `NpnoInstrument::variant_label` and formatted by `full_display_name()`, checked by `piano_sample::tests::factory_npno_labels_channels_and_stroke_strides`, `tools/npno_field_audit.py`, and `test_audit_local_factory_and_arm_image`). OS v1.66 ARM checks `CNSP` at `0xC00B95E4`, validates header words at `0xC00B9C9C..0xC00B9DB8` (`CNSP + 0x22`, `CNSP + 0x628`), reads `0x606` header bytes from file `0x42` into `sound_obj + 0x5899` (`0xC00B8D10`), and copies individual fields into `sound_obj + 0x5EA2..0x641E` (`0xC00B8650..0xC00B8808`: `0x44..0x47`, `0x48/0x68/0x88` names, `0xA8`, `0xAA..0xB5` -> `+0x5F07..0x5F12`, `0xB7` -> `+0x6399`, `0x438..0x43C` -> `+0x6313..0x6317`, `0x4C8` -> `+0x6398`, `0x549..0x54B` -> `+0x641A..0x641C`, `0x5CC` -> `+0x641D` [boolean gate at `0xC00B28D8`, `0` in all 38 factory files], `0x5CD` -> `+0x641E`; `0xB6` is not copied in that block). Only when the format version word is `0x464` (literal at `0xC00B90D8`, `cmp r2, #6` at `0xC00B87B0`; all 38 factory `.npno` files carry `0x464` at file offset `0x42`, checked by `tools/npno_field_audit.py`, VERIFIED), the 128-entry table copy loop (`0xC00B8814..0xC00B888C`) copies `0x0B8` -> `+0x5F13`, `0x138` -> `+0x5F93`, `0x1B8` -> `+0x6013`, `0x238` -> `+0x6093`, `0x2B8` -> `+0x6113`, `0x5CE` -> `+0x6193` (122 keys, tail padded), `0x338` -> `+0x6213` (nonzero in 36/38; bit-identical to `0x54C..0x5CB` in all 38/38 factory `.npno` files), `0x3B8` -> `+0x6293`, `0x448` -> `+0x6318` (only values `{0, 127, 128}` across all 38/38), and `0x4C9` -> `+0x639A` (nonzero in 38/38, EMPIRICAL via `tools/npno_field_audit.py`: acoustic pianos span `80..20` down to `70..10` — e.g. `Studio Grand 2`, `Black Upright`, `Romantic Upright` are `70..10`; Clavinet/Harpsichord and `EP4`/`EP5`/`EP6` are flat `30`; `Ballad EP1` spans `80..20`, `EP1 Deep Timbre` `27..50`, `EP2 Ideal Timbre` `30..58`, `EP3 Shallow Close` `74..30`, `Wurlitzer 1` `30..60`, `Wurlitzer 2` `75..20`). The range `0x679..0x727` is not a separate table: it lies inside `0x064E..0x074E` (low bytes of `key_counts[21..=108]`, A0..C8, already parsed). The `0x76`-byte stroke record reader (`0xC00B5034..0xC00B5498`) byte-swaps `+0x00..0x03`, `+0x06..0x0B`, `+0x0C..0x1B`, `+0x1C..0x2B`, `+0x2C..0x2D` (`0xC00B52C0..0xC00B5324`), `+0x2E..0x31`, `+0x34..0x35` (`0xC00B5298..0xC00B5328`), and `+0x36..0x71` (continuing beyond `0xC00B525C` through `0xC00B5498`; leaving `+0x32..0x33` unswapped among those named). Downstream playback semantics of `0x338`, `0x448`, and `0x4C9` remain open for special modes (Soft Release, sustain pedal, String Res). On a normal MIDI 60 vel 100 note-on + note-off of `White Grand XL 6.3.npno` (OS v1.66 ARM LLE ablation, 9 select + 584 key messages) and with String Res + sustain pedal CC64=127 (225 key messages), zeroing `0x338 + 0x54C`, zeroing `0x448`, and setting `0x4C9 = 20` each produced 0 select diffs and 0 audio-parameter value diffs (only SHARC voice-slot pointer addresses rotated). Soft Release was not separately toggled.
- `0x00B8..0x0138`: 128-byte lookup table mapping every MIDI note (`0..127`) to its sampled root key (`0xFF` = out of range).
- `0x01B8..0x0238`: 128-byte lookup table of signed 8-bit integers (`i8`) encoding fine-tuning calibration (`tuning_cents`).
- `0x0238..0x02B8`: 128-byte lookup table of velocity tier boundaries per key.
- `0x064A` (`u16 BE`): channel count (`1` mono, `2` stereo; VERIFIED: 38/38 factory `.npno` files hold 17 mono / 21 stereo / 0 other, 19,970/19,970 adjacent stroke pairs satisfy `next_offset == offset + npages * (1022 * channels)` with 0-byte error, and 20,008/20,008 strokes fit within file length, checked by `piano_sample::tests::factory_npno_labels_channels_and_stroke_strides`, `tools/npno_field_audit.py`, and `test_audit_local_factory_and_arm_image`); `0x064C` (`u16 BE`): `nstrokes`.
- `0x064E..0x074E`: 128 `u16 BE` stroke counts per MIDI key (`sum == nstrokes`), assigning sequential records in the stroke table to their sampled `root_key`.
- `0x0756..`: `nstrokes` fixed-stride `0x76` (`118`) byte stroke records:
  - `+0x08..+0x0C` (`u32 BE`): `CNSP`-relative offset (file offset = `0x2C + off`).
  - `+0x0C..+0x0E` (`u16 BE`): `(flags_hi << 8) | vel_low` (`0` normal, `1` damper-down, `2` release/key-off).
  - `+0x0E..+0x12` (`u32 BE`): decoded sample frame count `total_frames` (`~35,000 Hz` storage rate).
  - `+0x12..+0x14` (`u16 BE`): page count (`npages`).
  - `+0x14..+0x1C` (`4 x i16 BE`) & `+0x1C..+0x24` (`4 x i16 BE`): Page 0 initial fixed-LPC history `(h[-4]..h[-1])` for L and R channels.

#### Paged `1022 * channels`-Byte Fixed-LPC Audio Codec
- Page header `[b0, b1]`: `b0` tracks encoder attenuation (`0..=47`, unscaled on decode), `order = b1 >> 5` (`0..=4`), `nbits = b1 & 0x0F` (`3..=14`).
- Payload (`1020 * channels + 2*(channels-1)` bytes = `1020 B` mono / `2042 B` stereo) packs signed `nbits` two's-complement LPC residuals in **LSB-first bit order across `u16 BE` words** (interleaved `[L, R]` when `channels == 2`), using standard FLAC fixed-LPC orders `0..=4`.
- Pages overlap by **64 frames** (`p > 0` continues with the history 64 frames prior to the end of page `p - 1` and drops the redundant 64 overlap frames).
- Normalized PCM scales `y as f32 / 8192.0` (`±7782` typical integer peak).

#### Rust API (`crates/nord-core/src/cbin/piano_sample.rs`)
- `NpnoInstrument::parse(bytes: &[u8]) -> Result<NpnoInstrument, String>`
- `NpnoInstrument::root_key_for_note(&self, note: u8) -> Option<u8>`
- `NpnoInstrument::cents_detune_for_note(&self, note: u8) -> i8`
- `decode_npno_stroke(raw_payload: &[u8], channels: u16, npages: u16, total_frames: usize, init_left: [i16; 4], init_right: [i16; 4]) -> Result<(Vec<f32>, Vec<f32>), String>`
- `decode_npno_stroke` rejects a `total_frames` word above `npages * floor((1022 ch - 2) * 8 / ch)`, the most its pages can hold at any residual width, and reserves no more than the pages decode to at their own widths. The word is untrusted file data.
- `encode_npno_stroke(left: &[f32], right: Option<&[f32]>, nbits: u8, order: u8) -> ([i16; 4], [i16; 4], u16, Vec<u8>)` (synthetic fixture encoder)

### 5.3 NSMP Sample Library Format & Fixed-LPC Audio Codec (`.nsmp4`)

The `.nsmp4`/`nsmp` assets store the `NSMP` marker at offset `0x2C`, a 12-byte prefix at `0x30..0x3B`, and a big-endian tagged chunk stream starting at `0x3C` (`tag: [u8; 4]`, `chunk_id: u32 BE`, `length: u32 BE`, `payload`). See [nsmp4-and-npno-cnsp-codec.md](../research/nsmp4-and-npno-cnsp-codec.md).

Recognized chunks and layout:
- `\0hdr`: instrument name at payload offset `10` (up to 32 bytes) and author at `76` (up to 32 bytes, EMPIRICAL: byte 74 is zero in all 195 factory `.nsmp4` files and byte 76 is non-zero in 191, [file-feature-gaps](../research/file-feature-gaps.md)).
- `\0map`: a 128-entry table of 10-byte records starting at offset `6`, a `u16 BE` zone record count at `0x524` and that many 16-byte records from `0x526` (`root_key`, `key_high`, `key_low`, `00 00 00 00 01`, `u32 BE` `stroke_id`, `00`, `vel_min`, `00`, `vel_max`). Stroke id `0` is a zone like any other. VERIFIED ([sample-pitch-census](../research/sample-pitch-census.md)). Version 21 also holds the Unison fields (`cbin/sample_unison.rs`): in the 10-byte record of key `k`, the neighbour keys `a, b, c, d` at `12 + 10 k`; at `0x510` three width bytes (percent, one per setting); at `0x51D` the centre gain of setting 3, `u24 BE`, `2^20` = 1.0. VERIFIED ([synth-sample-unison](../research/synth-sample-unison.md)). At `0x508`, three `u16 BE` detune words are parsed as `raw * 25 * 100 / 65536` cents (ASSUMED: manual OS v1.66 ARM disassembly `0xC01E219C..0xC01E21AC`, `add r0, r0, r0, lsl #2` twice in units of `1/65536` semitone, no committed check yet; `0, 15, 40` -> `0.0, 0.5722, 1.5259` cents). Per-key bytes `0..2` (`6 + 10 k + 0..3`, signed 24-bit BE, unity `0x100000`) are read by the OS v1.66 ARM loader (`0xC01D7EA0..0xC01D7F78`), combined with the header word at `map + 0..3`, and stored at `sample_obj + 0x7D0 + 4 k`; per-key bytes `3..5` are skipped without loading (`0xC01D7F08..0xC01D7F30`, unused). Section fields `0x506..0x523` are loaded at `0xC01D859C..0xC01D8A00`: `0x506` (`u8` clamped `0..=1` -> `+0x27C`), `0x507` (loaded `ldrsb` into `strb` at `+0x2A0`, read unsigned via `ldrb` at `0xC01E55CC`), `0x508..0x50F` (4 x `u16 BE` -> `+0x2A2, +0x2A4, +0x2A6, +0x28E`), `0x510..0x512` (Unison widths -> equal-power pairs `+0x2A8..+0x2BC`), `0x513..0x515` (`ldrsb` into `strb` at `+0x2C0..+0x2C2`), `0x516` (`ldrsb` into `strb` at `+0x290`), `0x517..0x522` (4 x `u24 BE` Q20 -> `f64` at `+0x2C8, +0x2D0, +0x2D8, +0x298`; `0x520` is `strd` `[r5, #-8]` with `r5 = obj + 0x2A0` at `0xC01D89D0`), and `0x523` (`u8` -> `+0x288`). Parsed into `SampleMapGains` (`cbin/sample.rs`, version 21 gated). In the OS v1.66 Unison voice builder (`0xC01E54BC..0xC01E595C`), `+0x27C` (`0x506`) selects the Unison mode (`1` in all 195 factory `.nsmp4` files), `+0x288` (`0x523`: `0` in 128, `2` in 60, `3` in 7) enables the unsigned `+0x2A0` (`0x507`: `108` in 178, `96` in 17) threshold check, `+0x2A2/+0x2A4/+0x2A6/+0x28E` (`0x508..0x50F`) provide Unison 1/2/3 detunes (`0x508 = 0` and `0x50E = 0` in all 195; `0x50A = 15` in 186, `20/0/30` in 9; `0x50C = 40` in 182, `30/50/0/60` in 13; EMPIRICAL: `15` and `40` correspond to `0.573` and `1.525` cents in `synth/sample_unison.rs`), and `+0x2C8/+0x2D0/+0x2D8` (`0x517/0x51A/0x51D`) provide Unison 1/2/3 voice gains (`0x517`, `0x51A`, and `0x520` are `0x804DD` / `-6 dB` in all 195 factory files; only `0x51D` varies). `0x513..0x516` (`+0x2C0..+0x2C2`, `+0x290`) and `0x520` (`+0x298`) are not read in the Unison voice builder; their consumers are unknown. `+0x7D0` (per-key bytes `0..2`) has only 3 direct refs in `0xC01C0000..0xC01F5000` (init `0xC01D7078`, load `0xC01D7DD8`, `memset` clear `0xC01DB034`) and 0 literal pool hits; no read was found in sample playback. VERIFIED (`test_map_gains_arm_offsets_v166`). The header word times the word of the sounding key is the level of a sample note ([sample-map-gain](../research/sample-map-gain.md), VERIFIED on the LLE, `tools/sample_map_gain_check.py`; played under the opt-in `--sample-map-gain`); the instruction that applies `+0x7D0` is untraced.
- `\0sty` (92 bytes in library 4.1, 108 in 4.2): the per-sample preset a normal load writes into the layer (`cbin/sample_style.rs`, `SampleStyle`): `+3` amp velocity setting `0..=3`, `+7` vibrato rate (`0` = none / the 5.5 Hz default, else raw = byte - 1, `2 + 6 raw / 127` Hz), `+79` Amp release knob (first of three values — **VERIFIED** offset/law on OS v1.66: parser `0xC01D2988` -> object `+0x224`, apply `0xC01C1ACC` -> block `+0x1F4` as `(n - 64) << 24`, `tools/sty_parse_map.py`, `tools/sty_apply_map.py`; in 108-byte records with `+94 != 0` and `+95 == 1` the byte at `+98`). EMPIRICAL: fitted against the stored values of the 213 factory SAMPLES layers (velocity 178, vibrato 202, release 149 match; [sample-style-chunk](../research/sample-style-chunk.md)); the other bytes are not decoded (OQ77). Across all 23 108-byte (library 4.2) factory files (`tools/nsmp4_field_audit.py`, EMPIRICAL), bytes `+92..+107` take only two values (16 files zero except `+94 == 1`, 7 String Quintet files carrying the special release curve at `+96..+104`); bytes `+92`, `+93` and `+105..+107` are zero in all 23 files and remain unused/untraced (OQ77). A 108-byte record with `+94 != 0` and `+95 == 1` also holds the special release of a String sample, three curves at `+96..+104` (`cbin/sample_string_release.rs`, **VERIFIED** run of the ARM loader, [sample-string-release](../research/sample-string-release.md)). `meta` (12 bytes, chunk version 1): `bank0_CODE.bin` contains 61 4-byte-aligned `atem` hits, all below `0xC00A0000` (0 hits at or above `0xC00A0000`, `tools/nsmp4_field_audit.py`, EMPIRICAL), including `atem` + version 1 at `0xC0016560`; whether the OS v1.66 ARM sample audio loader reads it via a table lookup is unknown.
- `\0cat` (8 bytes, version 7): `payload[0]` = `category`, `payload[1]` = `subcategory`, `payload[2..8]` = `0` across all 195 factory `.nsmp4` files (VERIFIED: 1:1 bijection with the 15 factory sample folders, `test_cat_chunk_factory_bank_bijection`). In OS v1.66 `bank0_CODE.bin`, `tac\0` appears 235 times across `0xC00164C8..=0xC0048224` and 0 times at or above `0xC00A0000` (VERIFIED: `test_cat_tag_scan_v166`); a table-driven lookup by the ARM loader is not ruled out, so loader usage is unknown. Parsed as `Nsmp4Instrument::category` (`Nsmp4Category`).
- `\0stk`: 68-byte header (`stroke_id` at `+0x00`, `root_key` at `+0x05`, `u16 BE` `sample_rate` in Hz at `+0x06`, `channels` (`1`/`2`) at `+0x08`, `u32` flash-word boundaries `w1..w4` at `+0x12/+0x1B/+0x24/+0x2D`, one-shot flags at `+0x29..+0x2B`, gain dB at `+0x39`), zero-word padding to the first non-zero 32-bit BE frame header `w`, and variable-length fixed-LPC frames (`ns = w & 0x3FFF`, `order = (w >> 14) & 7`, `loop_mark = (w >> 18) & 1`, `nbits = ((w >> 19) & 0xF) + 1`, `fl = (w >> 23) & 1`) packing `wpc = (spc * nbits + 31) / 32` MSB-first `u32 BE` words per channel (word-interleaved L/R pairs for stereo). Sustained sounds (`payload[0x29..0x2B] == [0, 0]`) loop seamlessly across `[s3, total_frames]`. In OS v1.66 ARM (`0xC01D9284..0xC01D9494`, manual disassembly, no committed check yet, EMPIRICAL), the `\0stk` reader reads `+0x05..+0x37` sequentially into stroke descriptor offsets `+0x18..+0x50`: `+0x05` (`root_key`) -> `+0x18`, `+0x06..+0x07` (`sample_rate`) -> `+0x1C`, `+0x08` (`channels`) -> `+0x20`, `+0x09..+0x0B` -> `+0x24`, `+0x0C` -> `+0x28`, `+0x0D..+0x0F` -> `+0x2C`, `+0x10..+0x11` discarded, `+0x12..+0x15` (`w1`) -> `+0x30`, `+0x16..+0x1A` discarded, `+0x1B..+0x1E` (`w2`) -> `+0x38`, `+0x1F..+0x23` discarded, `+0x24..+0x27` (`w3`) -> `+0x40`, `+0x28..+0x2A` -> `+0x44`, `+0x2B..+0x2C` discarded, `+0x2D..+0x30` (`w4`) -> `+0x48`, `+0x31..+0x32` discarded; for chunk version `> 10` (v11), `+0x33..+0x36` -> `+0x4C` and `+0x37` (tail filter selector, `tools/nsmp4_tail_census.py`) -> `+0x50`. The loop ends at `+0x37`, so it reads neither `+0x39` gain (changing it does not move the LLE level, [sample-map-gain](../research/sample-map-gain.md)) nor the trailing `f32 BE` at `+0x3E` (20.0 in 5442 of 7418 factory strokes, 0.0 in 32, `0.380915..13.880469` in 1944 strokes across 51 files: 16 `Bass`, 2 `Choir`, 17 `Guitar_Plucked`, 16 `Percussion Tuned`; `tools/nsmp4_field_audit.py`, EMPIRICAL). Consumers of descriptor fields `+0x24`, `+0x28`, `+0x2C`, `+0x48`, `+0x4C` and the reader of `+0x3E` are not yet traced. See [`cbin::sample`](../../crates/nord-core/src/cbin/sample.rs).

### 5.4 `.ns4b` Backup Archive Reader (`crates/nord-core/src/cbin/backup.rs`)

`.ns4b` archives are standard PKZIP files whose entries use method `0` (`ZIP_STORED`). `Ns4BackupArchive` parses ZIP central-directory/local-header records without external runtime dependencies so users can list and load `.npno`, `.nsmp4`, and `.ns4p` entries directly from a legally owned `.ns4b` archive or extracted folder. Entry sizes come from the zip header, which a hostile file controls (`NS4_LIBRARY` can name any file): `read_entry_by_index` and `read_entry_prefix_by_index` compare the size to read with the bytes left in the file after the payload offset and return `CbinError::BitstreamError` before allocating when the entry runs past the end. Test: `test_an_entry_claiming_more_bytes_than_the_file_holds_is_an_error_not_an_allocation` (`backup.rs`).

**Untrusted input.** Every count, length and offset in a user file is untrusted. A parser returns an error (or `None`) instead of panicking, and no single allocation is sized by a header word alone: the `.ns4b` entry list is bounded by the central directory's bytes, `rewrite_backup` rejects an entry that starts at or after the central directory, `NpnoInstrument::parse` reads at most `nstrokes` key counts, and `NpnoLevel::parse` reserves no more records than the file holds. `NpnoSound::from_npno_bytes` rejects strokes whose page bytes add up to more than twice the file (`EMPIRICAL` 0.999 at most on the 38 factory pianos; the margin is `ASSUMED`). `crates/nord-core/tests/parser_fuzz/` mutates synthetic `CBIN`, `.ns4b`, `.nsmp4` and `.npno` fixtures with fixed seeds and fails on a panic or on one allocation above 1 MiB + 64 bytes per input byte (`ASSUMED` bound). A longer local run: `NS4_FUZZ_ITERS=1000000 cargo test -p nord-core --test parser_fuzz`.

### 5.5 `.ns4b` Backup Writer (`cbin/backup_writer.rs`, `cbin/backup_store.rs`, `cbin/crc32.rs`)

`rewrite_backup(archive, reader, writer, edits)` streams an archive (the Factory Restore backup is 3.14 GB, never loaded whole) and applies `EntryEdit::Put { name, data }` (replace in place, or append when the name is new) and `EntryEdit::Remove { name }`.

| Part | Behaviour |
|---|---|
| No edits | verbatim copy, ZIP64 archives included |
| Untouched entry | its local-file region (header, data, any descriptor) is copied byte for byte; its central record is copied with only the local-header offset patched |
| Replaced entry | new `ZIP_STORED` local header (version, time and date kept from the central record, data-descriptor flag cleared, CRC-32 and sizes recomputed), central record patched in place (flags, method, CRC, sizes) |
| Added entry | appended after the last local entry; version 20, DOS date 1980-01-01, UTF-8 flag only for non-ASCII names |
| Removed entry | local region and central record dropped |
| Central directory and end record | original records in original order (minus removed, plus added); entry counts, size and offset patched; the archive comment and the one-byte central extra field of the real archive are kept |
| `meta.xml` | an ordinary entry: stays byte-identical unless the caller puts a new one. `ASSUMED`: the manifest only names product, OS and Sound Manager versions (section 2), so storing programs does not change it; confirm by restoring an edited backup on hardware |
| Refused | ZIP64 archives with edits, offsets or sizes over 4 GB, duplicate or conflicting edits, removing a missing name, a rewrite onto the input path, a read-only destination |
| File output (`rewrite_backup_file`, `cbin/atomic_file.rs`) | writes a temporary file in the destination directory, syncs it and renames it over the destination only on success; a failed write leaves an existing destination as it was. A symlinked destination stays a link (its target is replaced, or created when missing; a link loop is refused) and existing permissions carry over. A destination hard linked to the input is replaced by a new file, so the input keeps its bytes |

`SlotIndex::read` maps programs and Live slots to their entries by header (`bank_index` at `0x0C`, `location_index` at `0x0E`). **Program names are not in the payload, only in the entry file name.** `store_edits(index, programs, cleared, lives)` turns "program P at (bank, loc)" into edits: it replaces whatever entry sits at that location; the entry path is `Program/Bank <A-H>/<name>.ns4p`; a name clash with another entry gets ` (2)`; paths the new set no longer uses are removed, so a Swap or Move of programs inside one bank is a set of plain replaces. Live slots replace the entry whose header names the slot, else `Live/Bank 1/Live <slot>.ns4l` is added.

Evidence (Factory Restore RevK v1.66, 3 143 490 731 B, 1171 entries, all `ZIP_STORED`, no data descriptors):

| Check | Result |
|---|---|
| `ns4 backup-store in out` (no edits) | `cmp` identical, SHA-256 equal |
| `ns4 backup-store in out --program <that program's own bytes> --bank A --loc 38` (replace path, every offset recomputed) | `cmp` identical |
| same with `ns4 store-program ... --tempo 141` applied first | 15 bytes differ: 4 local-header CRC, 4 central-record CRC, 7 inside the one 868 B entry; `meta.xml` and all other entries equal |
| header scan of the archive entries | 384 programs in banks A-F, 64 locations each (`0..63`); 8 Live entries with location = slot |

```bash
# Write one program (and/or a Live slot file) into a copy of a backup; other entries stay identical:
ns4 backup-store in.ns4b out.ns4b --program edited.ns4p --bank A --loc 38 [--name "Program name"]
ns4 backup-store in.ns4b out.ns4b --live live-1.ns4l --slot 0
```

GUI: Settings, Library & Firmware has **Load Live slots from the backup** (standalone and plugin). **Export backup** is in the library code (`export_backup`, default `<name>-edited.ns4b`) but has no control in the current UI. Export applies the program library (STORE, Organize) and the Live slots to a copy: a stored program is patched onto the archive program of the same cell (`export_into`: panel edits of the Synth sound and the FX chains are written back, section 5.7; the rest comes from that program; `ASSUMED` limitation: a stored program does not remember which program it was edited from). `ProgramDecoded::to_cbin_file_like` merges per field like presets (section 5.6): a field whose encoding the edit does not change keeps the archive bits, including raw values the decoders collapse (OQ31), and a changed field is written whole (`cbin/bitstream.rs`, `merge_fields`), so an unedited program re-encodes to the identical file (before: 224 of 384 factory programs changed), a moved archive program only gets its header location rewritten (payload bit-identical), emptied locations lose their entry. See [midi-and-control.md](midi-and-control.md) section 5.2 for the Organize flow.

**Presets (`cbin/backup_presets.rs`).** `.ns4o`, `.ns4n` and `.ns4y` entries carry their location the same way (`bank_index` `0x0C`, `location_index` `0x0E`, `0..63`) and live in `<Organ|Piano|Synth> Preset/Bank <bank + 1>/<name>.<ext>`. `PresetIndex::read` maps them, `preset_edits(index, puts, cleared)` turns "preset P at (section, bank, loc)" into edits with the same rules as `store_edits` (replace in place, new bank folder when the bank changes, ` (2)` on a name clash, vacated paths removed). VERIFIED on the factory backup: `python tools/preset_slots.py "<backup>.ns4b"` prints 544 presets (Organ 64 in bank 0, Piano 64 + 32 in banks 0 and 1, Synth 6 x 64 in banks 0 to 5) and `problems: 0` (no duplicate location, location `<= 63`, folder `Bank n+1` equals header bank + 1). Preset Organize ([midi-and-control.md](midi-and-control.md) section 5.3) feeds it; Export backup applies program and preset edits in one rewrite. `ASSUMED`: capacity of banks beyond the factory content (Organ 2, Piano 2, Synth 8); the preset payload is never touched, only the header location.

### 5.6 Preset Library entries: decode, load, store (`cbin/section_preset.rs`, `engine/preset_load.rs`, `engine/preset_capture.rs`)

**Payload.** `VERIFIED`: the payload of an `.ns4o` (135 B), `.ns4n` (147 B) and `.ns4y` (493 B) is byte for byte the section block of a program (Organ `0x11`, Piano `0x0C`, Synth `0x1E`, section 4.1), so the program decoders read presets unchanged. `SectionPreset` (`Organ` / `Piano` / `Synth`) wraps the three decoded blocks; `from_file`, `pack`, `to_file(bank, loc, category)` (new header, reserved zero), `to_file_like(template)`, `resolve_sounds(archive)` (the `.npno` / `.nsmp4` entries a preset names, same hashes as a program) and `target_layers(single)`.

**Checksum.** `CbinFile::{compute_checksum, checksum_ok, refresh_checksum}` (`cbin/checksum.rs`): CRC-32 of the bytes `0x2C..EOF` (see the header table; D51).

**Lossless encode.** The decoders keep every raw value of the factory set (section 5.8, OQ31 resolved: `pack(decode(file))` is the file for all 544 presets and 384 programs); a value outside that set (a reserved bit, an unseen enum value) can still collapse. `to_file_like(template)` therefore writes only the fields where the edited preset's encoding differs from the encoding of the preset decoded from the template, each of them whole (`merge_fields`); an unedited preset gives the identical file (header, category, checksum), an edit changes only the edited fields and refreshes the checksum.

**Load.** `Stage4Engine::load_section_preset(preset, single)` (undoable variant `load_section_preset_undoable`) calls `apply_organ_section`, `apply_piano_section` (per layer `apply_piano_layer`) or `apply_synth_section` (`apply_synth_layer`): the layers, the effect chains (`0x36`) and the levels with their morph deltas. `apply_program` is built from the same functions. Layer Scene (manual p.43): a section preset switches the layers its enable flags name on in the playing scene and the whole section off in the other scene; a single-layer preset (Shift + PIANO / SYNTH) takes layer A of the file into the chosen layer, switches it on in the playing scene and leaves the other scene alone (`ASSUMED`: which layer of a multi-layer file a Single Layer load uses is not in the manual). GUI: `ProgramEdit::LoadPreset` is a control operation (shadow engine, one `SwapState`, Undo "Load Preset"), `library/preset_load.rs` reads the entry, `Stage4PanelState::apply_section_preset` mirrors the display controls, and the sounds it names are decoded like a program's (`Piano not found` / `Sample not found` as for programs).

**Store.** `ProgramState::capture_section_preset(section, base)` = the section block of `export_into` on top of `base` (the preset the section was loaded from, else the init preset) plus the layer enable flags of the playing Layer Scene. Export backup writes it with `to_file_like(base file)` (header and category of the base, every unmapped bit kept) or `to_file(bank, loc, 0)` without a base. The Synth sound and the effect chains are written back by the inverse mapping (section 5.7, OQ30 narrowed); `ASSUMED` limit: the header category of a new preset is the base's or 0 (OQ26).

| Check | Command | Result (Factory Restore RevK v1.66) |
|---|---|---|
| Header, size, schema, CRC-32, payload size | `python tools/preset_check.py "<backup>.ns4b"` | 937 CBIN files (384 `ns4p`, 8 `ns4l`, 64 `ns4o`, 96 `ns4n`, 384 `ns4y`, 1 `ns4t`), problems: 0 |
| Decode, bit-identical re-encode, merged edit touches only its bits, finite render after load | `ns4 preset-check "<backup>.ns4b"` | Organ 64 (0 lossy decodes), Piano 96 (4), Synth 384 (136), 544 presets, problems: 0 |

Tests: `cbin/checksum.rs`, `cbin/section_preset.rs`, `engine/preset_load.rs`, `engine/preset_capture.rs`, `preset_cli.rs`, `tools/tests/test_preset_check.py`, GUI `library/preset_load_tests.rs`, `library/preset_export.rs`, `library/export_presets_tests.rs`.

### 5.7 STORE of the Synth sound and the FX chains: inverse mappings (`synth_params_export.rs`, `engine/program_fx_export.rs`)

`ProgramState::export_into` (program STORE, Live slots, `capture_section_preset`) writes the engine back into the base `ProgramDecoded`. Besides levels, octaves and the Organ / Piano panel it now inverts `synth_params::apply_decoded_layer` and `Stage4Engine::apply_fx_chain`. Control thread only (it clones layers and allocates); `process_block` is untouched.

**Rule.** The base is the reference: a field is written only where the engine value differs from what the base produces (`export_decoded_layer` applies the base to a reference `SynthLayer` and compares the mapped engine fields; `invert_fx_chain` keeps a base value that still projects onto the engine value). An unedited layer therefore returns the base, and `pack` + the field merge (5.6, programs too) keep every bit the decoders collapse (OQ31).

| Group | Written back (engine field to decoded field) |
|---|---|
| Oscillator | `osc_mode`, `waveform` (not for SAMPLES); Wavetable index, FM ratio index (low 4 bits of `wave_id`); Osc Ctrl from the active mode (`wavetable_position`, `fm_amount`, `supersaw_detune`, pulse width) to `detune`; `pitch_cents` to fine / coarse (the base split is kept while the fine part fits `-64..=63`) |
| Filter | model, on, cutoff Hz, resonance, drive, env amount, KB track, filter ADR (s to ms), velocity (`> 0.5`), cutoff morph deltas |
| Envelopes | amp ADR, amp velocity (`round(3 v)`), osc env ADR, amount, to pitch, velocity |
| Modulation | LFO shape, dest, rate, amount; Vibrato mode, delay, rate, amount (cents to `0..10`); pattern on |
| Arpeggiator | run switch, mode, direction, zig zag, KB sync, Master Clock, RANGE (Arp: thirds, Gate: envelope hardness), rate or Master Clock division |
| Voice mode | unison, mono / legato, priority, glide (`sqrt(sec / 2) * 10`) |
| FX (per chain) | Mod 1 / Mod 2 type, enable, rate, amount; Amp cabinet and variation, drive, EQ, mid frequency; comp; delay on, time or sync division, mix, feedback, analog, ping pong, filter, feedback effect; reverb model, variation, color, amount; the nine morph delta sets |

Organ chains A and B load from one block: an edit of either is stored (A first).

**Left with the base** (`LOSSY_FIELDS`, `LOSSY_FX_FIELDS`; not representable exactly in the engine, never overwritten): `sample_id`, `osc_type`, `osc_category`, `osc_wave` (the engine keeps only the derived waveform); pattern steps, accent, gate and pan words (engine gate lengths are eighths, the file has the four codes `E q Q .`; only `pattern.enabled` is written); `lfo_mst_clk`, `filter_env_dedicated`, `knobs`; `osc_ctrl_morph`, `filter_resonance_morph` (no engine slot); Mod 1 clock sync, the morph bases, the amp filter resonance (carried by the Mid dB field), Mod 1 Auto Wah / Pump (no file value known), reverb color raw 3. `pan` and `enabled` belong to the layer mix state.

| Check | Command | Result (Factory Restore RevK v1.66) |
|---|---|---|
| Inverse: `pack(inverse(engine(x))) == pack(x)`, 1152 Synth layers, all chains | `ns4 preset-check "<backup>.ns4b"` | 0 problems |
| Unedited STORE byte round trip + one cutoff edit (Synth) | same, per preset | 544 presets, 0 problems |
| Unedited STORE byte round trip + one cutoff and one reverb edit | same, per program | 384 programs, 0 problems (224 changed before the program merge) |
| Random decoder payloads (synthetic, in memory) | `cargo test -p nord-core synth_params_export program_fx_export` | 1500 Synth presets, 6000 FX blocks round trip |

`ns4 store-program <base> <out> [--layer A|B|C] [--cutoff HZ] [--resonance 0-1] [--reverb-mix 0-1] [--drawbars d1,...,d9] [--percussion on|off] [--vibrato on|off] [--organ-fx off] [--organ-only]` applies such edits to the engine before the export (`--drawbars`, `--percussion` and `--vibrato` edit Organ layer A, positions 0 to 8; `--organ-fx off` disables all Organ effect blocks; `--organ-only` leaves the Organ section in both scenes (`section_enable_i = section_enable_ii = 0b100`), so Piano and Synth layers are silent: used for the drawbar sweep of [core-vs-lle-audio](../research/core-vs-lle-audio.md)). `ASSUMED`: hardware accepts a backup whose edited fields moved onto the nearest table index (cutoff, ADR times, delay time are quantised by the packer); needs a Stage 4.

**Program-wide panel state** (`engine/program_export_panel.rs`), written only where it differs from what `apply_program` sets from the base:

| Panel state | Written to |
|---|---|
| Layer on / off, Scene I and II | section enable bits, per-section layer flags (I) and `enable_ii_mask` (II). A section with no layer on only loses its section bit. A scene with every layer off cannot be told apart on load (`apply_program` falls back to the stored layer flags) |
| Transpose | stored value plus panel value, clamped to +/-6; enabled when not 0. Global Transpose is not a program setting |
| Organ Vibrato / Chorus | per-layer on bit; the B3 type, or the Vox type for a Vox layer set to V1 to V3 |
| KB Zone | `kb_zone` of each of the seven layers |
| Piano / Synth sound picked since the load (GUI, `library/program_save.rs`) | `name_hash`; `sample_id` and the Sample oscillator mode |

**Panel switches** (`engine/panel_store.rs`): Synth and Organ SUSTPED, PSTICK, the pitch stick range, KB Hold, the GLOBAL effect flags, the Aux KB switch and curve and the Extern settings. The engine keeps what the loaded program stores and what the panel showed after the load. STORE writes the panel value of a setting changed since, else the loaded program's value (also to another location); without a load a setting still at its start value keeps the bits of the program stored over. The GROUP / GLOBAL reset that ends a standalone load (`clear_program_fx_sharing`) is part of the load, not a panel change. A captured (Live) state carries both.

**Not written** (the file keeps the base bits): the GROUP modes (never stored by the hardware), the Aux KB layers, Layer Scene, FX enable, the pedal switches, and the fields of `LOSSY_FIELDS` / `LOSSY_FX_FIELDS`.

**Firmware check.** The v1.66 ARM recall of a stored file reads back the values written: [program-store-recall](../research/program-store-recall.md).

**GUI STORE / STORE AS** (Modern UI Save window, standalone). The preset keeps a `.ns4p` in `<config>/programs/`, written from a snapshot of the control thread's engine over the file the program was loaded from (`to_cbin_file_like`, so every unmapped bit and header byte stays), or over a fresh file for a program with no source. Overwrite replaces the preset's file, Save as New makes another one, loading the preset loads the file. While SOLO is on, the layer switches of both scenes stay as the base program has them (manual p.42: Solo is not part of a program), so a layer switched during SOLO is not stored either. The plugin keeps its presets without a file (the DAW project holds the program).

### 5.8 Collapsed raw values: what the bits are (`cbin/synth_raw.rs`, `cbin/piano_preset.rs`, `cbin/organ_preset.rs`, `preset_bits.rs`)

OQ31 (resolved, D67). `ns4 preset-check <backup> --bits` groups every payload bit where `pack(decode(file))` differs from the file into runs and prints section, bit position, raw and re-packed value, preset count. Before this section: 4 Piano presets and 136 Synth presets (17 clusters), plus 181 of 384 programs (Organ). Now 0 of 544 presets and 0 of 384 programs differ (`ns4 preset-check` on the Factory Restore RevK v1.66 backup: `544 presets; problems: 0`, no run listed by `--bits`). Positions below are layer-relative to a Synth sound block (`0x2F`, sound A at payload bit 1472, B 1856, C 2240).

| Cluster (sound-relative bits) | Presets | Firmware field | What it was | Decoded field |
|---|---|---|---|---|
| `+218..220` value 3 (bits 219-220 of A, B, C) | 28 / 28 / 45 layers | `Edt_Syn_kFltType` (0..5, `arm-edit-params.csv`) | Filter type LP+HP; decoded as `Lp12` like type 0 | `raw.filter_type`; `filter_model_of_type` (3 stays `Lp12` in the engine, `ASSUMED`) |
| `+221..227` low 2 bits | 4 | `Edt_Syn_kFltFreq` base | cutoff step the display table repeats (`FILTER_CUTOFF_HZ_TABLE[1] == [2]`) | `raw.cutoff_idx` |
| `+78..84`, `+202..208`, `+325..331`, `+332..338` | 2 to 11 each | `Edt_Syn_kOscEnvDcy`, `kAmpEnvDcy`, `kFltEnvDcy`, `kFltEnvRls` | decay / release steps the display table repeats (steps 98, 100, 103, 110) | `raw.osc_env_idx`, `knobs` (amp, filter) as hints |
| `+171..194` | 1 to 5 | `Edt_Syn_kLFOAmt` morph deltas (Wheel `+171`, Aftertouch `+179`, Pedal `+187`, 8 bits each) | morph assignment of LFO Amount (e.g. Mod Wheel to LFO depth), dropped on pack | `lfo_amount_morph` |
| `+294..317` | 1 to 12 | `Edt_Syn_kFltEnvAmt` morph deltas (`+294`, `+302`, `+310`) | morph assignment of Filter Env Amount, dropped on pack | `filter_env_amount_morph` |
| `+140..163` | 0 in the factory set | `Edt_Syn_kLFORateClkDiv` morph deltas | same shape as the two above (kept for symmetry) | `lfo_rate_morph` |
| Piano layer `+70..72` (payload bits 174 and 176) | 4 | `Edt_Pno_kEq` (0..7) | Clav EQ mask `1` Soft, `2` Treble, `4` Brilliant (manual: Soft, Treble, Soft+Treble, Brilliant, Soft+Brilliant, Treble+Brilliant, Soft+Treble+Brilliant); raw 6 and 7 collapsed to `Bright` (the firmware stores a per-note gain mode for it, D209, [piano-timbre-gain](../research/piano-timbre-gain.md)) | `timbre_raw`; `timbre_of_raw` (`Bright`, `ASSUMED`; raw 5 stays `Dyno2`) |
| Organ layer B `+233..236` (program bits 985..988) | 181 of 384 programs | per-layer percussion flags of layer B | only layer A was decoded, layer B packed `false` | `percussion_on_b`, `percussion_soft_b`, `percussion_fast_b`, `percussion_third_b` |

**Why the table steps collapse.** The envelope, cutoff and LFO rate tables are firmware display strings rounded to 2 or 3 digits (`D59`, `ENV_DECAY_MS_TABLE` etc.), so neighbouring steps share a value and value to index returns the first. `SynthLayerRaw` keeps the stored index; `hinted_idx` writes it while `table[index]` still equals the field value, so an edit (a different value) takes the nearest step as before. Layers built in code carry no raw set (`raw: None`) and behave as before.

**Engine.** Nothing new is applied: LP+HP, the Clav rocker EQ, the three morph slots and the layer B percussion have no engine model (`ASSUMED` approximations above; `LOSSY_FIELDS` lists the Synth ones so STORE leaves them with the base). Evidence: `VERIFIED` that the clusters are exactly these fields (every run of the table above is gone, test `collapsed_synth_values_round_trip`, `clav_eq_values_six_and_seven_round_trip_and_an_edit_wins`, `layer_b_percussion_flags_round_trip`); the field names and the `0..5` / `0..7` ranges come from `docs/research/arm-edit-params.csv` (OS v1.66). The meaning of filter type 3 as LP+HP follows the manual order and the panel table (`ui_state/synth/tables.rs`), not a firmware enum string (`EMPIRICAL`).

**Still unmapped (not collapsed, kept in `raw_payload`).** The Piano reserved bit `+69`, the Leslie code `2` (decodes as Stop), Piano touch `3`, morph delta raw `255` (writes clamp to `254`): none occurs in the factory backup. The field merge of 5.6 stays as the safety net for them.
