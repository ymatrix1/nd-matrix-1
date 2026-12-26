# Master Clock: keyboard sync and external MIDI clock

Code: `crates/nord-core/src/engine/clock_sync.rs`, `midi_clock.rs`, `midi_clock/fw.rs`. Evidence: [master-clock-fw](../research/master-clock-fw.md).

## Keyboard sync (`MasterClockKbdSync`)

Opt-in `--pump-clock-kbd-restart` (`FirmwareFx::pump_clock_kbd_restart`). Restarts the position word of the PUMP clock.

| Stored value | On the first key after nothing is held | Status |
|---|---|---|
| 0 `Off` | nothing | VERIFIED |
| 1 `Soft` | restart if the position moved at least one beat since the last hold ended | rule VERIFIED; pedal release as the mark ASSUMED |
| 2 `Hard` | restart | VERIFIED |

## External MIDI clock (standalone)

| Law | Switch | Range | Report |
|---|---|---|---|
| One beat mean ([D1573](../decisions/D1573-external-midi-clock-extern-arp-and-clav-rocker.md)) | default | 30..300 BPM | every 6 clocks |
| Firmware estimator ([D1651](../decisions/D1651-soft-keyboard-sync-and-firmware-midi-clock-tempo.md)) | `NS4_MIDI_CLOCK_FW=1` | 24.0..397.4 BPM | every accepted clock |

The command path and the delay time clamp to 24.0..397.4 BPM. No input of the default settings leaves 30..300.
