# Firmware panel, menu and setting functions the manual does not describe

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 update, unpacked with `ns4 inspect`; User Manual v1.6x edition N (nordkeyboards.com, read with `pdftotext`); the booted ARM harness; [arm-edit-params](arm-edit-params.csv); [arm-oled-render](arm-oled-render.md) (all menu pages and titles); `tools/arm_pan_mode.py`.
- **Question:** what does the firmware offer on the panel, in menus, settings and messages that the manual does not describe, and what does this project do with it?

MIDI controllers the manual omits are a separate inventory (PR 1836). Pedal menu types are covered by PR 1844.

## Result

| Area | Finding |
|---|---|
| System, Sound, Output, Pedal, MIDI, Extern, Aux KB menus | Menu strings compared with the manual's menu chapter (p.57-64): no page without a manual entry found. EMPIRICAL (read by eye) |
| Synth layer pan from the panel | **Undescribed gesture.** Found, see below |
| Edit parameters with no menu page | See the table below. None has a known panel control |
| Messages | `Incompatible pedal`, `Faulty pedal` are not in the manual text (searched). `Nord TP-1: Sustain only` is |

## Synth pan mode

The manual lists `Synth A / B / C Pan` only in the MIDI controller appendix (CC 40, 41, 36). No text describes setting the pan on the panel.

| Fact | Status |
|---|---|
| The panel key at matrix position `(0x04, 1, 6)` (key id 70) turns the Synth level faders into layer pan pots; the popup reads `Pan Synth A`, `-10.0` to `+10.0` (the stored -60..60 over 6) | VERIFIED (`arm_pan_mode.py`) |
| The DSP gets the two pan gain words `0xC1390 / 0xC1391` on PNO and both ORG cores: 1.3333 / 0, 1 / 1, 0 / 1.3333, the law of `synth/layer_pan.rs` | VERIFIED (same run) |
| The mode takes effect on release and stays; in it the Organ and Piano faders show and pan nothing | VERIFIED (same run) |
| The flag behind it is `Edt_Sys_kIsPanModeActive` | ASSUMED (the level widget subscribes to it) |
| How to leave the mode | **Not found.** No single key press (98 matrix keys), a second or long press, or 30 s of idle brought `Level Synth A` back |
| Which printed button the matrix position is | **Not identified.** The harness has no legend for it |
| Shift + that key | The faders then send and show nothing. Not explained |

The key works only with the firmware's modifier word reading "Shift up" (`0xC05846AC` bit 0, [arm-oled-render](arm-oled-render.md) s17.3). That is why the earlier key sweeps did not see it: the pan appears on the next fader move after the release, not while the key is held.

```bash
uv run --with unicorn python tools/arm_screens.py boot target/fw_unpacked/bank0_CODE.bin \
    target/fw_unpacked/bank0_SRAM.bin --out target/oled/state.bin
uv run --with unicorn --with capstone --with pillow python -I tools/arm_pan_mode.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin
```

## Parameters with no menu page

Names from the firmware's edit table. No behaviour was traced unless said.

| Parameter | Range, default | Note | Here |
|---|---|---|---|
| `Sys_kIsPanModeActive` | 0..1, 0 | the pan mode above | pan law ported (opt-in `--synth-layer-pan`), no pan control in the UI |
| `Sys_kIsProgLevelActive` | 0..1, 0 | probably the `Volume Level Offset` page's mode | none |
| `Sys_kVibATGain` | -10..90, 0 | by name, a gain for aftertouch vibrato | none |
| `Sys_kFxFollowEnable` | 0..1, 0 | by name, FX focus follows the layer focus; `Fx Follow` is in the string pool | none |
| `Sys_kSeamlessMode_DEV` | 0..1, 1 | developer switch | none |
| `Sys_kPianoFixedKey_DEV`, `kPianoFixedVel_DEV`, `kPianoPlayMode_DEV` | 0..89, 0..201, 0..1 | developer switches | none |
| `Sys_kSmpCycleCnt_DEV`, `kSynPresetStore_DEV` | 0..1, 0 | developer switches | none |

## Comparison with this project

| Item | State |
|---|---|
| Layer pan sound | `synth/layer_pan.rs`, opt-in (D1400) |
| Layer pan control (panel, host parameter) | missing |
| MIDI CC 40, 41, 36 (documented) | not received |

## Implications

- Nothing small and clear was left to implement in this package without editing files of open PRs: the sound side of pan exists, and the control needs the GUI, the plugin parameters and `engine/midi_dispatch.rs` (PR 1836).

## Follow-ups

1. Identify the printed button of `(0x04, 1, 6)` and how to leave the mode (a real keyboard, or the panel controller table).
2. After PR 1836: receive CC 40, 41 and 36 and add a pan control; decide whether `--synth-layer-pan` becomes default.
3. Trace `kVibATGain` and `kFxFollowEnable` to their consumers.
4. Messages outside the menu string clusters were not enumerated one by one against the manual.
