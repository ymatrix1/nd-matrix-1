# Reverb GLOBAL on: the 2.5 / 3.25 layer scale cells (negative result)

- **Checked:** 2026-12-16
- **Sources (committed docs and code only; no new firmware run):** [piano-layer-law-chain](piano-layer-law-chain.md) s1 and s3, [piano-receiver-scale](piano-receiver-scale.md) s5.2 and s6.2, [synth-layer-level-law](synth-layer-level-law.md) s3, [lle-fx-stage-install](lle-fx-stage-install.md) rounds 38 to 41, `crates/nord-core/src/engine/{mix,sharing}.rs`.
- **Status:** resolved in s7 (2026-12-23); s1 to s6 are the history.
- **Question:** how does Reverb GLOBAL on (edit id `0x1B9`, byte `[mixer + layer + 0x5B8]`) enter the layer level chain, does the native core reproduce it, and is there a simple wiring or law to port opt-in?

## 1. What is known (all VERIFIED earlier, restated)

| Item | Reverb GLOBAL off | Reverb GLOBAL on |
|---|---|---|
| Piano A, B word at fader 127 | 1.0, FX core 1 rows 15, 16 | **2.5**, rows 5, 6 (cell 5) |
| Synth A, B, C word at fader 127 | 1.0, rows 17..19 | **3.25**, rows 7..9 (cell 9) |
| Organ A, B | 1.6 | 1.6 (same) |
| Fader law | `(v / 127)^2` | the same law times the cell (`-0.05 * cell` at 0) |

The rows differ, not only the scale. With GLOBAL on the same bus pointers (`0xC0470 / 78`, `0xC0458 / 60 / 68`) are read through a second set of FX rows. That is the firmware's "reverb after the fader" path, and the 2.5 / 3.25 are the gain of that second row set.

## 2. What the native core does

`Stage4Engine` models GLOBAL structurally only: `fx_sharing.reverb_global` bypasses the per-layer reverbs and runs one shared reverb on the mixed bus after the faders (`engine/mix.rs`, `engine/sharing.rs`). It applies no cell. Fader law, per-layer FX and the shared reverb are unchanged by this note.

## 3. Why no opt-in was implemented

1. **Not a free gain.** A `x2.5` or `x3.25` on the layer word with GLOBAL on is +8.0 / +10.2 dB on the dry path. Nothing says the dry path is that much louder on hardware: the second row set feeds the global reverb input, and the cell may compensate a reverb input scale of the same FX unit (the open item of [piano-layer-law-chain](piano-layer-law-chain.md) s3). Applying the cell to the engine's dry mix would move 358 programs' levels on an unverified reading.
2. **No measurement exists.** No hardware clip has GLOBAL on with a known fader ([piano-layer-law-chain](piano-layer-law-chain.md) s3), and `tools/compare_core_lle.py` has no GLOBAL-on case, so there is no measured core-versus-LLE gap to fit or verify against.
3. **The LLE route is not ready.** The harness runs the FX units with the layer words as the ARM sends them ([lle-fx-stage-install](lle-fx-stage-install.md) round 38), but the program-reverb stage chain is installed as inert stubs (rounds 19 to 23) and Vox stays silent. A run of FX core 1 with the row 5 to 9 words at 2.5 / 3.25 would show only the input path, not the reverb input scale, until that chain is installed.
4. **The DSoundman fader.** Its taper (OLED value against cap position) is still unknown; the clip reads -2.7 dB at OLED 0.7 against -3.1 dB linear and -6.2 dB squared. It does not touch the GLOBAL cell and stays a hardware-sweep item.

## 4. Implications

- No code, default or spec change. The engine's `(v / 127)^2` fader stays correct for GLOBAL off; with GLOBAL on the firmware dry gain is not reproduced and not claimed.
- The two open items of the layer level law stay open, now with a defined route.

## 5. Second pass (2026-12-16, firmware run, still negative)

| Route | Result | Tag |
|---|---|---|
| DSoundman fader taper from the ARM fader handler | **Not decodable there.** The host ARM has no ADC: the panel scan is 98 key bits plus 10 encoder bits ([firmware-gesture-timings](firmware-gesture-timings.md) s5), so the fader cap to value taper lives in a panel controller outside the v1.66 host image. The first follow-up 3 is withdrawn | VERIFIED (committed census) |
| Gate stage | FX core 1 `0x244C7A` (listing): `g = MAX(smoothed gate, 0)`, input `DM(0, I4)` and `DM(2, I4)` times `g`, summed into the accumulators `DM 0xC2862` and `0xC286A`. A cell is a plain linear gain on that bus; it adds no reverb input scale | VERIFIED (listing) |
| Row table at rest | `lle_golden --dir C:/tmp/lledir5 --scenario pno-key --ticks 4000` with `NS4_LLE_DM_DUMP=fx1:c2780:160` (B3, GLOBAL off): rows 0..4 hold 1.14 / 1.14 / 0.25 x3, **rows 5..9 hold 2.5 / 2.5 / 3.25 x3** (pointers `0xC0470 / 78 / 58 / 60 / 68`): the cells already sit in the second row set while the program is GLOBAL off | VERIFIED (run) |
| GLOBAL-on LLE case | Needs a program with `Edt_Com_kEffectsRvbGlobal` = 1 in the ARM EEPROM image and the global reverb stage records, still inert stubs ([lle-fx-stage-install](lle-fx-stage-install.md) rounds 19 to 23, 40). Not run | not done |

Reading: the second row set is table-resident and linear; whether the dry path is really +8 / +10 dB louder depends on the unmodelled stage downstream of `0xC2862`. No opt-in is justified yet.

## 6. Follow-ups

1. Run the FX core 1 second row set (rows 5..9, pointers as in s1) in `sharc-fxlive` with 2.5 / 3.25 against 1.0 on rows 15..19, same bus input, and record the output of the global reverb stage and the dry lane (the reverb input scale is the quantity to find). Needs the stage records of the global reverb installed, as in [reverb-stage-gain](reverb-stage-gain.md) follow-up 1.
2. Add a GLOBAL-on case to `tools/compare_core_lle.py`; if the measured dry level gap is the cell, port it behind an opt-in (new decision number checked against `origin/main` at that time).
3. ~~DSoundman taper from the ARM~~ withdrawn (s5): a panel-controller fact, not in the host image.

4. (2026-12-17) Follow-up 1 is partly done: the firmware installs the stage records by itself once the type edit is delivered ([lle-program-reverb](lle-program-reverb.md), D313); the run needs the reverb line lengths first.

## 7. Resolved: the GLOBAL cells are not extra gain (2026-12-23)

- **Checked:** 2026-12-23. **Sources (local, never committed):** OS v1.66 images, `boot_log.jsonl` (`tools/arm_bulk_tables.py capture`), factory programs "B3 Old Forest" and "Smooth Lead", `lle_golden --scenario pno-key`, `lle_engine_run --boot-log`.
- **Question:** what does the firmware write to the chips under Reverb GLOBAL, and what does it do to the sound?

**Correction.** Two earlier versions of this section (PR 1339 and PR 1350) said the stored flag has no effect in the LLE. That was wrong: they patched file byte `0x32`. The program payload starts after the 48-byte `CBIN` header, so payload bit 49 is file byte **`0x36`**, mask `0x40`. No run in them changed the flag. They also lacked `boot_log.jsonl` at first, which leaves the B3 programs silent.

### What the ARM writes (flag off against on, "B3 Old Forest", Hall installed)

| Item | Off | On | Tag |
|---|---|---|---|
| Synth A level word, FX core 1 `DM(0xC28D1..D4)` | `0.28669` = `(v / 127)^2` of the program's stored synth A level (0.53543) | `1.0` | VERIFIED (run) |
| Synth A cell row, `DM(0xC27EA..)` | 3.25 at boot | 3.25 at boot | VERIFIED (run) |
| Reverb stage rows of the five buses | from `DM(0xB63EE)` | from `DM(0xB6418)`, `0x2A` words later: after the level stage | VERIFIED (run, post logs); "after the level stage" is read from the audio below |

The sender's law under GLOBAL is `cell x (v / 127)^2` into the cell row (s1, [piano-layer-law-chain](piano-layer-law-chain.md) s1). So the level **moves** from the level slot to the cell row. The harness boot sends the cell row without the fader (3.25 x 1), so an unpatched GLOBAL-on render is `1 / (v / 127)^2` too loud: +10.85 dB for the B3 program, +5.04 dB for "Smooth Lead" (level 0.748).

### The audio

`NS4_LLE_DM_POKE` writes the word the ARM's law gives, `3.25 x 0.28669`, to `DM(0xC27EA..ED)` of the GLOBAL-on run:

| Compared with the GLOBAL-off render | Difference signal |
|---|---:|
| GLOBAL on, unpatched | -6.6 dB |
| GLOBAL on, cell row patched, reverb amount 0 | **-106.8 dB** |
| GLOBAL on, cell row patched, amount 127, note / early tail / late tail | -96 / -87 / -76 dB |

Zeroing rows 7..9 removes the same signal from the off and the on render (they agree to -120 dB), so the cell row is in the path in **both** modes: 3.25 is not a gain that GLOBAL adds. VERIFIED (run, one program, synth bus 0).

### Conclusion

- With the faders still, Reverb GLOBAL changes **neither the dry level nor the sound**. It moves the reverb behind the layer level, and a linear reverb cannot hear that.
- The native core already does this (one shared reverb after the faders). Test `global_reverb_sounds_like_the_layer_reverb_at_a_fixed_fader`. **Nothing is ported.** OQ94 is answered.
- A moving fader differs (the old tail is not scaled under GLOBAL). The native topology gives that too.
- Not run: the piano rows (cell 2.5) end to end, since the harness does not feed their buses. The ARM words follow the same law (s1), so the same reading is ASSUMED for them.

### Reproduce

```bash
export NS4_LLE_FIR_ACCEL=1 NS4_LLE_CORE_ALIAS=pno1:pno2 NS4_LLE_STRIP_TX=pno2:c0000:fx1:2 NS4_LLE_BOOT_POOLS=1 NS4_LLE_FX_INSTALL=2600,50 NS4_LLE_FX_EDIT_UNITS=fx1 NS4_LLE_FX_EDIT=1BA=8,1BC=0
# <lle dir>: images, boot_log.jsonl, arm/eeprom-organ.bin = "B3 Old Forest" with file byte 0x36 bit 0x40 cleared or set
NS4_LLE_DM_DUMP=fx1:c2780:400 lle_golden --dir <lle dir> --scenario pno-key --ticks 30000 --wav <out> --write --pins <pins>
# cell row patch for the GLOBAL-on run (3.25 x 0.28669 = 0x3F6E865F)
export NS4_LLE_DM_POKE=fx1:C27EA:3F6E865F:3000,fx1:C27EB:3F6E865F:3000,fx1:C27EC:3F6E865F:3000,fx1:C27ED:3F6E865F:3000
```
