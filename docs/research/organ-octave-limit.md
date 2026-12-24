# Organ and piano Octave Shift limit by key zone

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin` / `bank0_SRAM.bin` in the Unicorn harness, the OS v1.66 DSP images (LLE), factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b`. Numbers only (D20, D128).
- **Question:** OQ95: which ARM rule limits the organ Octave Shift by keyboard zone?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Rule

`0xC010AA00` (layer store) reads `Edt_Org_kOctaveShift` at the program load and passes it to `0xC01B0F6C(split, code, octave, kind, class)`. The result is what the layer plays:

`played = clamp(stored, -((lower - 9) / 12), (120 - upper) / 12)`

`lower` / `upper` are the keys of the layer's zone ([zone-key-ranges](zone-key-ranges.md)), integer division.

| Zone | Keys | Limits |
|---|---|---|
| no split | 21..108 | -1..+1 |
| below a middle split (C4) | 21..59 | -1..+5 |
| above it | 60..108 | -4..+1 |

| Item | Result | Status |
|---|---|---|
| Model against the ARM function, every split state (8 masks x 11^3 positions x 12 codes), both limits, classes 0, 1 and 2 | 767,904 calls, 0 mismatches (`tools/arm_octave_limit.py --check`) | VERIFIED (run) |
| Rust port against the model | digest `0x2D941720E3F865DB` (`engine/zone_octave.rs`) | VERIFIED (test) |
| Organ stores pass `kind` 0, class 0; `B3 Dual Samba` gets +2 for layer A (code 0) and +1 for layer B (code 6) | code hook during the program load | VERIFIED (run) |
| Class 2 is one step wider on each side; the synth stores pass it (section 5) | same function and code hook | VERIFIED (run) |

## 2. Native against the LLE

The table was measured with the oracle of before D1404, whose organ lane lost the right channel ([lle-fx-routing](lle-fx-routing.md) s9). It was not re-measured: read the difference between the columns, not the levels.

`B3 Dual Samba`, organ only, effects off, rotary as programmed, velocity 100. Dry third-octave colour gap (`tools/lle_census_audio.py`), mean absolute dB. The oracle script must carry the note (`run_oracle(..., script=...)`; its default is note 60).

| Note | Default | `--organ-octave-limit` | B3 options | B3 options and limit |
|---|---:|---:|---:|---:|
| 48 (lower zone, not limited) | 8.9 | 8.9 | 6.6 | 6.6 |
| 60 (upper zone) | 19.7 | **8.2** | 20.3 | **8.5** |
| 72 (upper zone) | 21.2 | **8.5** | 21.1 | **8.9** |

B3 options: `--b3-processor on --b3-scanner on`. EMPIRICAL (one deterministic run each). The LLE runs the ARM program load, so it applies the same routine: this checks the mapping into the native engine, not the instrument.

```bash
NS4_WAVE_TABLES=<OS update container> cargo run --release -p nord-tools --bin lle_census_native -- "$BACKUP" "$WORK" \
  --event 1500:on:60:100 --event 9500:off:60 --ticks 14000 --organ-only --only-file only.txt [--organ-octave-limit]
```

## 3. Factory programs affected

`cargo run --release -p nord-tools --bin organ_octave_census -- "$BACKUP"`: **1 of 384**, `B3 Dual Samba`, layer B, +2 played as +1.

## 4. The switch

`--organ-octave-limit` (`Stage4Engine::organ_octave_limit`, default off, D22). The limit is recomputed from the current split state for every render chunk and before an organ note starts, so panel split edits reach held notes; the stored shift is kept (export unchanged). Layer Init keeps the switch. No allocation.

## 5. Piano (`--piano-octave-limit`)

| Item | Result | Status |
|---|---|---|
| Piano stores call `0xC01B0F6C` with `kind` 0, class 1; synth stores class 2 | store address of each call matched against the layer stores of the booted harness (`B3 Dual Samba`, `Rotor EP`) | VERIFIED (run) |
| Class 1 gets the organ limits (only class 2 is widened) | section 1 check | VERIFIED (run) |
| Edit `Edt_Pno_kOctaveShift` (`0x14E`) on `Rotor EP`: -2, -1, 0, 1, 2 reach the layer as -1, -1, 0, 1, 1 | edit dispatch, return value of the routine | VERIFIED (run) |
| Factory programs affected | **0 of 384** (`organ_octave_census`, which lists piano layers too) | VERIFIED (run) |

LLE against native, `Amber Upright` with the piano octave of layer A rewritten to +1 and +2, no split, note 60, effects off, strongest partial:

| Render | Fundamental |
|---|---:|
| LLE, stored +1 | 524 Hz |
| LLE, stored +2 | 524 Hz (same partials as +1) |
| Native, stored +2 | 1049 Hz |
| Native, stored +2, `--piano-octave-limit` | 524 Hz |

EMPIRICAL (one program, one note). The harness has no piano library, so its note-on sends no voice message: the pitch evidence is the LLE's. The edited file is not a factory program.

With the piano limit in force, the release sample takes the key of the voice being released, so a split edit under a held note does not move only the release. What the firmware does in that case was not run.

The switch is the engine's `piano_octave_limit`, separate from the organ one (one per section, like `--synth-octave-limit`); default off, recomputed like the organ's.

## Implications

- The 18 to 20 dB of `B3 Dual Samba` in [organ-dry-gap-by-model](organ-dry-gap-by-model.md) was this rule.
- Default and `render_hash` unchanged.

## Follow-ups

- The synth native layer applies only the unsplit +/-2 (`--synth-octave-limit`); the per-zone form (class 2: one step wider than the organ's) is not ported.
- A split change while a key is held: the native layer moves the held note too; the firmware behaviour was not run.
- Remaining gap on this program (8 to 9 dB): Leslie, not attributed here.
