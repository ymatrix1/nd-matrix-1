# Library Manager ("ND Manager")

Offline sound library manager for Nord Stage 4 backups. It works without the instrument: it
never talks USB, it only reads and writes archive files. Crate `crates/nord-manager`, binary
`nord-manager`. Code, texts and tests are in English.

Structure: `library` (open archives, list programs and sounds), `plan` (pending bank edits), `sounds` (which sounds a save copies, memory, folder status), `save`, `bundle`, `error` (`ManagerError`, one typed error with the file or entry involved), and `ui` (egui window, feature `app`: `mod` state and file opening, `top_bar`, `libraries`, `banks`, `meters`, `sound_folder`, `duplicates`, `jobs` for the background save / export / folder scan, `text` for messages). `main.rs` only builds the window. A `.ns4p` that cannot be read or parsed is left out and counted in `Library::skipped_programs`, which the window reports.

## 1. Inputs

| File | Role |
|---|---|
| `.ns4b` | The first one opened is the **base**: its banks are the ones being organized |
| `.ns4pbundle` and the other Nord bundles (`.ns3fb`, `.np4pbundle`, ...) | Sources: their programs can be placed into the base; their pianos and samples come along |

All are `ZIP_STORED` PKZIP archives ([cbin-and-presets.md](cbin-and-presets.md) sections 2, 2.3). `library.rs` lists every `.ns4p` with its header slot and resolves the pianos (`.npno`) and samples (`.nsmp4`) it uses through the name hashes in the program (`piano.layer_*.name_hash`, synth layers in Sample mode `sample_id`; section 4.1), exactly as the emulator does.

## 2. Operations (`plan.rs`)

The base banks (`A..H` x `0..63`; slot label `A:11`..`H:88` = bank, page `loc/8+1`, position `loc%8+1`, as `nord-gui` `ProgLoc`) are copied into a `Plan`. Place (from any open library), swap / move, rename and clear only change the plan in memory. `Plan::changes` is the diff against the base.

## 3. Save (`save.rs`)

`save` writes a **new** `.ns4b` (never the base itself) through `rewrite_backup_file`: untouched entries are copied byte for byte, changed slots become `store_edits` puts and removes (section 5.5), and for each program placed from another library the pianos and samples the base lacks (by hash) are added. They come from the program's library, else another open library, else the sound folder (section 7). Their path is kept when it already lies under `Piano/` or `Samp Lib/`, else they go to `Piano/Imported/` or `Samp Lib/Imported/` (ASSUMED: the instrument resolves sounds by stem hash, not folder; confirm by restoring on hardware). Sounds no open library holds are counted and reported; the program is still written.

Limits: sound data being added is held in memory during the save; the writer refuses ZIP64 output (archive over 4 GB, section 5.5). Live slots and the Organ / Piano / Synth preset banks are not edited yet.

## 4. Export bundle (`bundle.rs`)

Chosen programs (any library) are written as a `.ns4pbundle`: programs at `A:11, A:12, ...` in pick order under `Program/Bank <letter>/<name>.ns4p` (` (2)` on a name clash), their sounds, and a `meta.xml` `<bundle version="1" product="46" product_version="166" content_version="0" source="-1">` with one `<file name depCnt dep<n>>` line per program, the shape of the Nord bundles in section 2.3. ASSUMED: Nord Sound Manager accepts this manifest; confirm by dragging an exported bundle into it.

## 5. Tests

`cargo test -p nord-manager`: in-memory backup and bundle fixtures (`library.rs` `fixtures`) cover listing and sound resolution, every plan operation, the save edits (sound copy, re-headed slot, valid checksum, rename / clear), a save to disk that reopens with the placed program and its sounds, and the bundle layout and manifest.

## 6. Not done

Programs of other instruments (`.ns3f`, `.np4p`, `.nw2p`, ...) are not converted; Sample Library 3 (`.nsmp3`) is not converted. Both need their formats decoded first.

## 7. Sound folder, memory meters and duplicates

Core: `nord_core::cbin::{sound_folder, sound_memory, sound_duplicates, sound_report}`. All only read; nothing deletes a sound or a program.

### 7.1 Sound folder

A directory (button, drop or command line argument; "Close folder" drops it, so a save no longer reads it) is scanned with its subfolders for `.npno` and `.nsmp4`. A file is listed when it starts `CBIN` and has tag `npno` / `nsmp` at `0x08` (VERIFIED on every one in the v1.66 Factory Restore: test `the_factory_bank_fits_both_memories`). Links to folders are not followed; `._*` files are ignored; other files with those extensions are counted as skipped. Each listed file is read once for its size and CRC-32.

The view shows each file's status against the base (in the backup, backup has another version under the same name, added on save, not in the backup) and how many bank programs use it (by name hash, as section 1). A save copies a folder file only when a placed program needs it and neither the base nor an open library has it. The bytes are copied unchanged; a file whose size or CRC-32 changed since the scan stops the save. The path is kept under `Piano/` / `Samp Lib/`, else `Imported/` (section 3). Bundle export does not read the folder.

### 7.2 Memory meters

Used = every `.npno` (piano) or `.nsmp4` (sample) entry of the base, since a save never removes one. Added = what the next save copies. By file size.

| Memory | Capacity | Factory Restore v1.66 | Tag |
|---|---|---|---|
| Piano | 2 x 2^30 bytes | 38 files, 2,107,223,472 bytes | ASSUMED |
| Sample | 2^30 bytes | 195 files, 1,035,508,992 bytes | ASSUMED |

The factory set is over 2e9 and 1e9 bytes, so decimal gigabytes could not hold it (test `the_factory_bank_fits_both_memories`, needs the local file). The instrument's block size and overhead are unknown, so the free figure may be optimistic. Going over is shown, not refused.

### 7.3 Duplicates

| Report | Scope | Rule |
|---|---|---|
| Same content | sounds of the base; sounds of the folder (each on its own) | same kind, size and CRC-32 |
| Same name | same | same stem (any case), different size or CRC-32 |
| Same program | the bank slots, with pending changes | `program_fingerprint`: the `CBIN` file without bank, location and checksum |

The v1.66 factory set has none of the three (233 sounds, 384 programs).

### 7.4 Modern UI

The emulator shows the same in Settings, Library, SOUND MEMORY (`modern_ui/overlays/sound_library.rs`, standalone and plugin). It has no save that copies sounds, so the meters show the backup alone and a folder file is only "in the backup", "backup has another version" or "not in the backup". Meters follow the primary backup (not merged banks). "Scan" reads the folder and the backup's programs on a worker thread; program use and duplicate programs are those of the backup as opened. Lists stop at 100 entries.

### 7.5 Not taken

Pack banks `I..Z` and "a folder as installed packs" are not modelled. ASSUMED: the manager keeps the banks `A..H` of the `.ns4p` header, as `modern_ui` does.
