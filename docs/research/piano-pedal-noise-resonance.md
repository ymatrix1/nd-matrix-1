# Piano pedal noise and string resonance in the firmware

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin` (listed with capstone), the 38 `.npno` files of the factory backup, the ARM harness (`arm_keydown.build_rig`, sounds loaded with `arm_piano_load`). The probe scripts were scratch files and are not committed, so harness runs below are EMPIRICAL.
- **Question:** the core makes pedal noise from random noise and string resonance from 12 resonators (`piano.rs`). What does the firmware do, and are the pedal sounds recorded?

No default changed. The pedal noise trigger is known (s3); the recordings are not available, so it is not ported (s5).

## 1. Pedal noise is a recording in a companion file

| # | Finding | Tag |
|---|---|---|
| 1 | Byte `0x44` of a `.npno` file is the sound category: 1 EGrand, 2 tine electric (EP1..EP9), 3 Wurlitzer, 4 Clavinet, 5 grand, 6 upright, 7 harpsichord, 14 / 15 digital, 16 mallet. The pool object holds it at `[sound + 0x6424]` | EMPIRICAL (38 files; object read for categories 3, 4, 5, 6, 15); the field is documented in [piano-sound-load](piano-sound-load.md) s4 |
| 2 | Selecting a sound (`0xC00AAA58`) loads it into slot 0 (`[core + 4]`), clears slot 1 (`[core + 8]`), then searches the second list `[core + 0x14]` for a companion of category 10 (for a grand), 11 (upright) or 12 (tine electric) and loads it into slot 1 | VERIFIED (listing `0xC00AAB04..0xC00AAE20`) |
| 3 | `0xC00BC334` (vtable `0xC02B0750`, offset `0x30`) calls the voice builder with the arguments of a note-off release voice only when slot 1 holds a sound and `[core + 0x361] != 0`, with the gain `[core + 0x364]` | VERIFIED (listing) |
| 4 | With a copy of a grand patched to category 10 loaded next to it, slot 1 is filled and a direct call of `0xC00BC334` starts a voice. Without a companion it starts none | EMPIRICAL (harness) |
| 5 | No category 10, 11 or 12 file is in the factory backup (38 `.npno`, no `.npdl`). The firmware knows the extension `npdl` in its file list (`0xC00B93D8`, string `0xC02AE080`) | EMPIRICAL (archive listing), VERIFIED (string, listing) |

Reading (ASSUMED): the companion is the `.npdl` file and holds the recorded pedal sounds. It lives in the instrument's piano flash and the backup does not export it. That matches the manual: Pedal Noise applies to grand, upright and tine sounds.

## 2. Menu gains

| Menu | Store | Tag |
|---|---|---|
| `Piano Pedal Noise Level` (id `0x8B`) | `10^(dB/20) * 786432` (0.09375 in Q23) at `[core + 0x364]`, 4 objects | VERIFIED (listing `0xC011C90C..0xC011C978`) |
| `Piano String Res Level` (id `0x8C`) | `10^((dB + [core + 0x358] + [core + 0x35C]) / 20) * 2^23` per layer at `0xC0539584` | VERIFIED (listing `0xC011C890..0xC011C904`) |

`0xC0539580` is written by id `0x35` (fine tune), not by `0x8B` (the dispatch compares at `0xC011C7A8..0xC011C7C8`; VERIFIED, listing). [organ-tone-source](organ-tone-source.md) said otherwise and is corrected.

## 3. Pedal noise trigger

**Updated 2026-12-26: the caller of `0xC00BAAB4` is found (OQ91).**

| # | Finding | Tag |
|---|---|---|
| 1 | `0xC00BAAB4` (slot `+0x10` of vtable `0xC02B0750`) takes a key, an on/off flag and a velocity: on goes to `0xC00BC334` (start), off to `0xC00BBAA4` (stop) | VERIFIED (listing `0xC00BAAB4..0xC00BAAE0`) |
| 2 | Its callers are the event type `0x28` branch of the layer dispatch `0xC00C8740`: `0xC00C8844` (on) and `0xC00C89CC` (off), one byte per key at `+0x430` pairing them | VERIFIED (listing `0xC00C87D8..0xC00C89D4`) |
| 3 | The events are built by the pedal handlers `0xC00D468C` and `0xC00D5C8C`, controller kind 0 (sustain), when they run in the deferred timer section (`[0x8000C000] == 2`) | VERIFIED (listing; run for `0xC00D468C` only) |
| 4 | So a `CC64` value on the serial input is read as a pedal **event code**, with the table below | VERIFIED (run: all 128 values, `tools/arm_piano_pedal_events.py`, 128 of 128) |
| 5 | With no companion loaded, `0xC00BC334` is reached and starts nothing (s1 row 4) | EMPIRICAL |

| `CC64` value | Events (key, velocity) |
|---|---|
| 1 | stop 10, stop 16 |
| 2..21 | stop 10, stop 16, start 14 at `38 - 2 (v - 2)` |
| 23 | stop 11 |
| 24..43 | start 10 at `38 - 2 (v - 24)` |
| 44..63 | start 16 at `38 - 2 (v - 44)` |
| 65..84 | start 11 at `38 - 2 (v - 65)` |
| 106 | stop 13 |
| 107..126 | start 13 at `38 - 2 (v - 107)` |
| 0, 22, 64, 85..105, 127 | none |

Stop events carry velocity 64. The keys (10, 11, 13, 14, 16) are the keys the companion file would be played at.

Why earlier runs missed it: they sent `CC64` 0, 64 and 127 only, which make no event. `CC66`, `CC67`, `CC4`, `CC11` and `CC1` were not swept; `CC66` and `CC67` take other cases of the same handler, which build no such event in the listing.

Not known: which key sounds like what (press, release, which pedal), what the velocity stands for (pedal speed is ASSUMED), and whether the pedal jack produces these codes (ASSUMED).

## 4. String resonance

**Prior work.** [piano-extra-voices](piano-extra-voices.md) s1..s4 found that with `CC64` = 127 the firmware makes the same level calls as with the pedal up: same stroke records, gains and voice count on 38 of 38 factory sounds (VERIFIED there). The same note finds that `.npno` files carry damper-down strokes (kind 1), and that grands and uprights start one as an extra voice on every note-on, pedal up or down. So the pedal does not add a voice at note-on, and the damper-down strokes are not by themselves a String Res effect.

| Finding | Tag |
|---|---|
| `0xC00C07D8` rewrites the gain `[voice + 0x2C]` of voices with `[voice + 0x18] & 0xC0` and recomputes the level of s2 | VERIFIED (listing) |
| `0xC00AD77C` takes a path at `0xC00AD8D4` when `[core + 0x2C7]` and `[core + 0x2C6]` are set and `[sound + 0x5F13 + key]` and a `[core + 0x246]` table allow it | VERIFIED (listing) |
| Both bytes read 1 after boot, and a note with `CC64` down went through that path | EMPIRICAL (harness, uncommitted script, one run) |

**Update 2026-12-23:** [piano-string-res](piano-string-res.md) shows the `0xC00AD8D4` path is the extra voice, and corrects an earlier reading: the builder's fourth argument (`0x1A0`, `0x200`) is a velocity word, not voice flags.

**Unreconciled (first pass).** The path at `0xC00AD8D4` may be the builder of the extra voice above (ASSUMED). The stroke kind it looked up read 0 in the harness, while the extra voice of a grand is kind 1; the field read may not be the kind. No DSP-side sympathetic resonance was traced. **Update 2026-12-26:** none is switched or fed by String Res ([piano-string-res](piano-string-res.md) s6).

## 5. What is missing

| Effect | Missing |
|---|---|
| Pedal noise | The companion files (from an instrument's piano flash). The trigger is known (s3); which recording each key holds is not |
| String resonance | Where `String Res` acts on the voices of [piano-extra-voices](piano-extra-voices.md); whether the path at `0xC00AD8D4` is their extra voice; whether the DSPs add a simulated resonance (`pno-module-chain.md`, `0x121E2B`) |

## Implications

- The synthesis in `piano/pedal_noise/` (D1424) stands in for a recording; a port needs the companion files, and a synthetic replacement would stay invented.
- The 12 resonators stay as they are.

## Follow-ups

1. Get a `.npdl` file (Nord Sound Manager or a flash dump of an owned instrument) and run s1 row 4 with it.
2. With a `.npdl` file: load it as the companion, send the codes of s3 and record which strokes start; then port it opt-in (the modelled noise stays the default, approved by ear).
3. Log the voices of a pedal-down note-on with `[core + 0x2C6]` toggled.

## 6. Looking for the companion file (checked 2026-12-23)

| Where | Result | Tag |
|---|---|---|
| Nord Sound Manager v9.26 (Windows), static strings | Has a `Piano Pedal` partition name, classes `SPartitionPedal` and `CCheckOldPedalSounds`, and `npdl` in its file extension list | EMPIRICAL (strings of the program) |
| The same program, PE resources | Icons (3.9 MB), 30 small `RCDATA` entries (48 KB) and a manifest; no room there for a recording, and no `CNSP` file found elsewhere in it | EMPIRICAL (7-Zip listing, byte scan) |
| `Nord Stage 4 Piano Banks Rev H.zip` (official download, central directory read with range requests, 71 KB) | 38 `.npno` files in folders and nothing else; no `.npdl` | VERIFIED (zip listing) |
| `Astoria_Grand_Sml_6.1.npno` (catalog download, 78,456,748 bytes) | Category 5; 671 stroke records, all on mapped roots; kinds 0 (normal) and 2 (release) only, like the factory `Sml` files. No record for a pedal sound | EMPIRICAL (header and record scan; audio bytes outside the records not checked) |
| Factory restore files of Stage 3, Stage 2 EX, Stage EX, Piano, Piano 2, Piano 3, Piano 4, Piano 5, Grand, Electro 4 SWHP and Electro 5, and Stage 4 RevJ v1.46 (official downloads; zip listings by range requests, Piano 2 downloaded whole) | No `.npdl` and no file named after a pedal in any of them | VERIFIED (zip listings) |
| Category byte of every `.npno` in those files except Stage 4 RevJ | Only 1..7 and 14..16; no 10, 11 or 12 | EMPIRICAL (header bytes; byte `0x30` in the older 24-byte header, `0x44` in the 44-byte one) |
| Its online catalog `https://nord-sound-manager.s3.eu-west-3.amazonaws.com/nord_content.xml` (dated 2026-12-16) | Neither `npdl` nor `pedal` occurs; the sound links end in `npno`, `nsmp`, `nsmp3`, `nsmp4` | EMPIRICAL (case-insensitive search) |
| [Nord User Forum, topic 26511](https://www.norduserforum.com/viewtopic.php?t=26511) "Pedal Noise is Gone!" (April 2025, read from a copy the owner pasted) | A Stage 3 on OS 2.64 with Sound Manager 9.14 shows a `Piano Pedal` partition: the posted screenshot lists one bank, locations 1 to 9, 26.9 MB free when empty. A poster says the file is `.npdl` (hedged). A Stage 2 owner got the file from Nord support; another owner loaded it into a Stage 3 with Sound Manager and pedal noise came back. A third says all pianos use the same pedal sounds, two of them | EMPIRICAL (user reports, one screenshot) |
| v1.66 OS firmware containers | All six segments unpack; no pedal file seen | EMPIRICAL |

So no public download was found. Routes left, both needing a person:

1. **From an instrument.** Connect it to Nord Sound Manager, open the `Piano Pedal` partition, note each file's name, size and version, and use Sound Down to save the `.npdl`. That the program allows downloading from this partition is ASSUMED. Keep the file in `.reference/`; never commit it.
2. **Ask Nord support** for the pedal noise file of an owned model. One owner got it that way (forum topic 26511, EMPIRICAL). The file is the vendor's: keep it in `.reference/`, never commit it.
