# Fields in Nord files that we do not support

- **Checked:** 2026-12-27
- **Sources (local, never committed):** the factory backup RevK v1.66 (384 `.ns4p`, 8 `.ns4l`, 384 `.ns4y`, 96 `.ns4n`, 64 `.ns4o`, 1 `.ns4t`, 38 `.npno`, 195 `.nsmp4`, 1 `meta.xml`); the parsers and engine code cited below.
- **Question:** which stored fields are (a) not decoded, (b) decoded but ignored or applied only behind a default-off switch, or (c) not reachable in the app?

How to read the counts:

- "Programs" is out of 384. "Sounds" is out of 38 pianos or 195 samples. The factory uses 36 pianos in 294 programs and 105 samples in 124 programs.
- Counts were taken with `ns4 convert --to-json`, `program_sweep` and one-off scripts over the headers. The one-off scripts are not committed, so treat those counts as indicative.
- "a" means no parser reads the field. It does not prove the field changes the sound.
- `*` marks a bit position derived from the firmware field order and widths ([arm-edit-params.csv](arm-edit-params.csv)), not verified. "bit" is inside the section block, MSB first.
- Engine behaviour per program feature (approximations, stand-ins) is in [feature-gap-census](feature-gap-census.md). This note covers stored fields.

## 1. Ranking by factory programs affected

| Rank | Gap | Programs | Bean |
|---|---|---|---|
| 1 | `.npno` header tables and stroke fields not read | up to 294 | `ns4-fg25` |
| 2 | ~~Default synth amp attack has no velocity~~ Not a gap: the full machine does not scale it ([synth-amp-env-lle](synth-amp-env-lle.md)) | 0 | `ns4-fg04` (scrapped) |
| 3 | Piano key release codes and tables off by default | 272 | `ns4-fg01` |
| 4 | Piano level slew | 272 | `ns4-gf6r` |
| 5 | Piano extra first voice played although the SMP mutes it | 250 | `ns4-fg01` |
| 6 | Pedal noise and String Resonance stand-ins | 240, 223 | `ns4-pdnr` |
| 7 | Synth filter cutoff, envelope amount | 233, 164 | `ns4-dowg`, `ns4-o000` |
| 8 | Piano reverb routine, insert level | 159, 108 | `ns4-fg03` |
| 9 | Delay line, Analog, ping pong, FLAM | 155, 49, 17, 11 | `ns4-fg20` |
| 10 | ~~Output routing bus per layer~~ Read and applied in Per Program mode | 0 | `ns4-fg11` (done) |
| 11 | Sample pitch, loops | 119 | `ns4-xndm` |
| 12 | ~~Synth LFO shapes, clock sync~~ Default since [D1678a](../decisions/D1678a-firmware-lfo-generator-by-default.md) | 0 | `ns4-fg16` (done) |
| 13 | Unison on stage waves (without an OS update file) | 95 | `ns4-om1b` |
| 14 | Piano Timbre, Unison, Clav variation | 80, 14, 6 | `ns4-fg02` |
| 15 | Synth Filter Drive fitted curves | 80 | `ns4-96r4` |
| 16 | `.nsmp4` per-key map value not read | 49 | `ns4-fg22` |
| 17 | GLOBAL FX flags ignored | 45 | `ns4-fg07` |
| 18 | Organ key click, rotary, scanner, B3 Bass, Farfisa, Pipe2 | 44, 24, 19, 4, 2, 4 | `ns4-fg08` |
| 19 | LP+HP filter host mapping | 40 | `ns4-gxha` |
| 20 | Synth layer pan ignored (plus 1 Drive with filter off) | 35 | `ns4-fg05` |
| 21 | Synth plain Mono envelope restart | 34 | `ns4-fg19` |
| 22 | Sample `sty` peaking EQ | about 34 | `ns4-sq7e` |
| 23 | FM, SHAPE saw, WAVE stand-ins | 25, 20, 12 | `ns4-fg17` |
| 24 | Pitch stick routing and bend range ignored | 21 (synth), 14 (piano) | `ns4-fg06` |
| 25 | Sample Unison (vibrato, glide and legato are default since [D1769](../decisions/D1769-firmware-sample-pitch-and-loop-default.md)) | 17 | `ns4-fg18` |
| 26 | Organ SUSTPED not decoded (closed: applied at a program load, [organ-sustped](organ-sustped.md)) | 11 (sounding layers) | `ns4-fg09` |
| 27 | Leslie stop mode, angles, mic distance, stop preset | 9, 9, 4, 3 | `ns4-fg10` |
| 28 | Amp cabinet on synth layers, To Rotary | 7, 2 | `ns4-fg21` |
| 29 | KB Hold ignored | 3 | `ns4-khld` |

Zero factory programs, but user programs can hit them: drawbar morphs (`ns4-fg15`). Extern and the Aux KB switch load since `ns4-fg14`.

Not counted in programs: preset references (`ns4-fg12`), `Settings.ns4t` (`ns4-fg13`), `.nsmp4` author (`ns4-fg23`) and other chunks (`ns4-fg24`), Live slots in the plugin (`ns4-fg26`).

## 2. Programs and presets

`.ns4o`, `.ns4n` and `.ns4y` payloads are the organ, piano and synth blocks of `.ns4p`, so each row applies to them too. Program blocks start at payload bit 360 (organ), 1440 (piano) and 2616 (synth).

| Format | Field | Cat | Evidence | Programs |
|---|---|---|---|---|
| `.ns4t` | System, sound and output settings load ([settings-file](settings-file.md)); MIDI and pedal settings are printed by `ns4_settings.py` only | c | `cbin/settings_file.rs` | 1 file |
| `.ns4p`, `.ns4l` | Organ SUSTPED, layer block bit +16 (A at organ 160, B at 408); applied at a program load since [organ-sustped](organ-sustped.md) | a | `cbin/organ_preset.rs`, `engine/pedals.rs` | 11 sounding (18 stored) |
| `.ns4p`, `.ns4o` | Leslie mic distance (organ bit 119), stop preset (115..118), rotor and horn angle (99..112), stop mode (122) and current speed (123..129) `*`. The engine loads the obsolete speed at 81..82 by default; `--leslie-program-fields on` takes 122 / 123, mic distance and stop preset ([leslie-program-fields](leslie-program-fields.md)); the angles are not used | a | `cbin/organ_preset.rs` | 4, 3, 9, 9 |
| `.ns4p` | Audio routing bus per program, global 294..311: decoded, applied in Per Program mode and stored ([program-recall-fields](program-recall-fields.md)) | read | `cbin/audio_routing.rs` | 126 differ from the commonest value |
| `.ns4p` | Preset position, name hash and layer count, global 50..281: decoded ([program-preset-refs](program-preset-refs.md)), no screen shows them | c | `cbin/preset_refs.rs` | SynA 175, SynB 116, SynC 84, PnoA 65, Org 32, PnoB 27 |
| `.ns4p`, `.ns4y` | Extern layer settings, synth layer +88..134 and CC values: read and applied from programs ([program-recall-fields](program-recall-fields.md)); `.ns4y` presets do not load them | read | `cbin/program_extern.rs` | 0 |
| `.ns4p` | Aux KB enable and curve (applied), FX enable, pedal tap, pedal Layer Scene, Layer Scene (decoded, not applied) | b | `cbin/program_panel.rs` | 0 |
| `.ns4p`, `.ns4y` | `SmpTimbre`, LFO-type UI flags, FX section focus `*`; superseded `_obsolete` fields | a | newer fields are decoded | UI only or unused |
| `.ns4p`, `.ns4y` | Arp rate morph (layer +182..205) | a | `cbin/synth_preset.rs` | 0 |
| all CBIN | Header `category_id` (only a fallback mask) | b | `engine/program.rs` | all |
| `.ns4p`, `.ns4n` | Piano `variation` (no effect seen on the Clav D6) | b | `engine/preset_load.rs` | 6 |
| `.ns4p`, `.ns4o` | Organ drawbar morphs | b | `engine/telemetry.rs` | 0 |
| `.ns4p`, `.ns4o` | Farfisa vibrato type (`farfisa_vibrato` off) | b | `organ/mod.rs` | 1 |
| `.ns4p` | KB Hold, pitch stick switches, synth bend range (`--program-performance`) | b | `engine/program_perf.rs` | 3, 14 piano, 21 synth |
| `.ns4p` | GLOBAL Compressor / Delay / Reverb (`--program-fx-global`) | b | `engine/program_fx.rs` | 45 |
| `.ns4p`, `.ns4y` | Synth layer pan (`synth_layer_pan`) | b | `synth/layer_pan.rs` | 35 |
| `.ns4l` | Live slots of a backup: Settings, Library & Firmware, "Load Live slots from the backup" (standalone and plugin) | read | `nord-gui/src/library/export.rs` | 8 files |

`.ns4b` holds no settings or menu store besides `Settings.ns4t`.

Read and applied by default (not gaps): KB zones, Master Clock keyboard sync, Synth SUSTPED, LP+HP filter, Vox vibrato type, transpose, synth morphs other than the arp rate, FX morphs.

## 3. Sample instruments (`.nsmp4`)

Offsets are chunk-payload offsets.

| Field | Cat | Evidence | Sounds / programs | Bean |
|---|---|---|---|---|
| `map` per-key entry bytes 0..2: 24-bit value, unity `0x100000`, 0.43 to 2.26. Looks like a gain (ASSUMED) | a | `cbin/sample.rs` reads only byte 6 | 83 / 49 | `ns4-fg22` |
| `map` per-key bytes 3..5: signed, possibly a tune (ASSUMED) | a | same | 4 / 1 | `ns4-fg22` |
| `map` other values at 0x506..0x523 (only 0x510 and 0x51D read) | a | `cbin/sample_unison.rs` | 0x506: 26 / 23; 0x513: 18 / 10; 0x523: 67 / 70 | `ns4-fg22` |
| `hdr` author: parser reads +74, text starts at +76, so it is always empty (checked: byte 74 is zero in all 195, byte 76 is not in 191) | a, c | `cbin/sample.rs` | 191 | `ns4-fg23` |
| `cat` category and subcategory (the app groups by backup folder) | a, c | `specs/cbin-and-presets.md` | 195 | `ns4-fg23` |
| `meta` chunk (12 bytes), `stk` +0x09..0x11, +0x2D, +0x3E | a | `cbin/sample.rs` | +0x3E: 51 / 32 | `ns4-fg24` |
| `sty` +14..24, +43..78 (peaking EQ groups) and other bytes | a | `cbin/sample_style.rs` | about 55 to 145 / 34 to 109 | `ns4-sq7e` |
| `sty` +80..88 velocity timbre data | a | same | 126 / 72 | tracked elsewhere |
| `sty` 4.2 extension +92..107 (only +95 and +98 used, ASSUMED) | a | same | 23 / 18 | `ns4-fg24` |
| `stk` +0x29 decay loop (`sample_loop_fw` off) | b | `render_opts.rs` | 49 / 31 | `ns4-xndm` |
| `map` fine tune, Unison neighbours, Fast Atk start (`sample_pitch_fw` off) | b | `synth_sample.rs`, `synth/sample_dyn.rs` | 4 / 4; all; 63 / 40 | `ns4-xndm`, `ns4-fg18` |

The older `.nsmp` and `.nsmp3` formats are not listed or loaded (`cbin/sound_folder.rs`). The factory has none.

## 4. Pianos (`.npno`)

Offsets are file offsets.

| Field | Cat | Evidence | Sounds / programs | Bean |
|---|---|---|---|---|
| Tables at 0x338, 0x448..0x5CC, 0x679..0x727 (only 0x4C8, 0x54B, 0x5CD read) | a | `piano/npno_level/fw_facts.rs` | 22 to 38 / 217 to 294 | `ns4-fg25` |
| Bytes 0x30..0x37, 0x45..0x47, 0xB6, 0xB7 | a | no reader | 0xB6: 11 / 60; 0xB7: 12 / 68 | `ns4-fg25` |
| Stroke record +0x2C..0x35 (looks like a second loop pair), +0x37, +0x3A | a | `cbin/piano_sample.rs` | 38 / 294 | `ns4-fg25` |
| Long name (0x68) and variant label (0x88) | a, c | `cbin/piano_sample.rs` | 38 / 294; 30 / 281 | `ns4-fg25` |
| Per-key release code (0x238), release type (0x4C8), release codes, Soft Release data (0x43C), key-up table (0x5CE) | b | `piano.rs` | up to 38 / 294 | `ns4-fg01` |
| Key-up level table (0x2B8) | b | `piano/npno_level/key_up.rs` | 36 / 281 | `ns4-fg01` (and `ns4-m2rq`) |
| De-emphasis row (0xB5) | b | `piano/deemphasis.rs` | 31 / 280 | `ns4-fg01` |
| String Res gate (0x54B), first undamped key (0x439), resonance level (0x5CD) | b | `piano.rs` | 21 / 88; 18 / 230; 12 / 56 | `ns4-pdnr` |
| Harpsichord touch (class 7); Clav timbre filter (class 4) | b | `piano.rs`, `piano/timbre_gain.rs` | 3 / 3; 1 / 8 | `ns4-fg01`, `ns4-fg02` |

Used by default: tuning table (0x1B8), key map, damper and release strokes, level model and hold-decay rates.

## 5. Reachability in the app

Most piano switches and `--sample-loop-fw` have no control in the GUI or plugin: the firmware panel shows a summary and a reset, not one checkbox per switch.

## Implications

- The widest gaps are default behaviour that is already ported behind a switch (synth attack velocity, piano voice and release, piano reverb and insert level, layer pan, pitch stick, GLOBAL flags). Closing them needs a comparison run, not new decoding.
- The widest undecoded fields are in the sound files (`.npno` tables, the `.nsmp4` per-key value). Their effect is unknown until traced on the ARM.
- `Settings.ns4t`: the MIDI and pedal settings are not loaded.

## Follow-ups

The beans in section 1. `ns4-fg22` first: a per-key gain would change the level balance of 49 factory programs, if the reading holds.
