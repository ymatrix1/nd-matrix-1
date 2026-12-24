# Aux KB and Extern velocity curves in the ARM

- **Checked date:** 2026-12-23.
- **Sources (local, never committed):** OS v1.66 image under the unicorn harness with the menu dial and the MIDI parser; OS v1.66 and v1.68 update files for the table locations. Nothing was checked on hardware.
- **Question:** which menu settings change velocity, where do they apply, and what is each law ([piano-touch-curves](piano-touch-curves.md) follow-up 1)?

Tags: VERIFIED = reproduced by a run. EMPIRICAL = read from the listing. ASSUMED = no evidence.

## 1. Settings

| Setting | Edit id | Values (default) | Acts on | Tag |
|---|---|---|---|---|
| Aux KB "Keyboard Curve" | `0x0E5 Edt_Com_kAuxKbdVelCurve` | Soft, Medium (default), Hard | notes received on the Aux KB channel, before all layers | VERIFIED |
| Extern "Keyboard Velocity" | `0x180 Edt_Ext_kVelCurve`, per Extern layer (only A turned) | Soft, Medium (default), Hard | Extern MIDI out only | VERIFIED |
| `Edt_Sys_kMIDIVelCurve` | `0x076` | 0..=2 (0) | no menu page, value cell or reader found (negative result, not proof) | EMPIRICAL |

## 2. Where

- Note handler `0xC00D1F48` replaces the velocity `v` with `r8 = C_k[v]` (`s16`, 9 curves of 128 from `0xC02B3140`). `k` = 2 or 1 by the virtual channel's profile type, else 6. VERIFIED.
- The Aux KB handler `0xC01047C4` stores the menu value into the profile type of virtual channel 16. The global channel stayed on curve 6 across the settings tried. VERIFIED. Section and layer channels did too. EMPIRICAL (the committed script sends only the global and Aux KB channels).
- Extern: `out = T_j[r8]`, 1024-byte tables from `0xC02B3AB8`, `j` = menu value + 1 (note-on `0xC01AD430`). VERIFIED to the MIDI-out queue; wire bytes not observed.
- Keyboard MIDI out uses the same tables at index 6, so it sends the velocity unchanged. EMPIRICAL.
- v1.68: curves at `0xC02B34A8`, tables at `0xC02B3E20`, contents identical (file check).

## 3. Laws

`T_j[C_j[v]] = v` for every `v` in 1..=127: each output table is the exact inverse of its curve.

| Setting | Law | `v` = 1, 32, 64, 100, 127 |
|---|---|---|
| Global, Aux Soft | `r8 = C6[v]` | 17, 93, 203, 416, 656 |
| Aux Medium | `r8 = C2[v]` | 4, 95, 201, 379, 560 |
| Aux Hard | `r8 = C1[v]` | 4, 58, 147, 299, 478 |
| Extern Soft (global note) | `T1[r8]` | 6, 49, 80, 119, 127 |
| Extern Medium | `T2[r8]` | 4, 31, 64, 106, 127 |
| Extern Hard | `T3[r8]` | 3, 20, 45, 91, 125 |

So the default Aux Medium is quieter than the global channel, and no Aux setting is louder than it.

Check: all 127 velocities through the emulated MIDI parser for each of the three settings, set through the real menus; Aux `r8`, global `r8` and Extern A output matched the formulas (9 rows of 127). An Aux note on an Extern layer was not sent: `T_j[C_k[v]]` for it is EMPIRICAL.

Reproduce (local image, never committed):

```bash
uv run --with unicorn --with capstone python tools/arm_velocity_curves.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/velocity-curves.snap
```

No exact closed form was found (power-law fits are off by 21 to 35 `r8` units), so the engine reads the tables from the user's OS update file.

## Implications

- `--firmware-velocity-curves` (`Stage4Engine::firmware_velocity_curves`), default off.
- Extern output follows section 3 exactly.
- Piano sounds with a level model take the velocity position of an Aux note from `r8`, as the voice init does: `T = byte[0xC0532664 + (curveId << 10) + r8]` (v1.68: `0xC0532A04`), read from the OS update file (D1416). VERIFIED: on the global curve the file's tables give the engine's `T(v)` for all 127 velocities (`fw_touch_positions.rs` test under `NS4_WAVE_TABLES`). With the soft pedal down the note keeps no position and plays the curve of the shifted velocity (ASSUMED). Sounds without a level model and the synth still take the nearest velocity.
- The piano and synth of the engine take a MIDI velocity, not `r8`. An Aux note reaches them as `T6[C_k[v]]`: exact for Soft. For Medium and Hard the piano velocity position is within 2 steps on Heavy and Medium Touch, and off by up to 15 steps at low velocities on Light Touch, because `C6` has no values between 17 and 34.
- The engine's own curves (powers 0.7, 1, 1.4) are up to 19 velocity steps from the firmware.

## Follow-ups

- An internal-velocity (`r8`) input on the synth would make its Aux curves exact.
- Internal keybed velocity path (OQ52); wire bytes of Extern out; hardware recording.
- In the harness a Clavinet D6 starts no voice for `r8` of 15 or less (Aux Medium 1..3, Hard 1..5). The gate was not located and is not ported.
- Where the two settings are stored in program files.
- The plugin does not take this switch.
