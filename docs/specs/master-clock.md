# Master Clock: keyboard sync and external MIDI clock

Code: `crates/nord-core/src/engine/clock_sync.rs`, `midi_clock.rs`, `midi_clock/fw.rs`. Evidence: [master-clock-fw](../research/master-clock-fw.md).

## Keyboard sync (`MasterClockKbdSync`)

Opt-in `--pump-clock-kbd-restart` (`FirmwareFx::pump_clock_kbd_restart`). Restarts the position word of the PUMP clock and, since 2026-12-27, the arpeggiator or Gate of every Synth layer that runs from the Master Clock (step 0 at once). It does not restart an LFO or a delay, as the firmware does not ([master-clock-fw](../research/master-clock-fw.md)).

| Stored value | On the first key after nothing is held | Status |
|---|---|---|
| 0 `Off` | nothing | VERIFIED |
| 1 `Soft` | restart if the position moved at least one beat since the last hold ended | rule VERIFIED; pedal release as the mark ASSUMED |
| 2 `Hard` | restart | VERIFIED |

With `--legacy-pump-clock-law` the position word does not advance, so `Soft` never restarts.

## External MIDI clock (standalone)

| Law | Switch | Range | Report |
|---|---|---|---|
| One beat mean ([D1573](../decisions/D1573-external-midi-clock-extern-arp-and-clav-rocker.md)) | default | 30..300 BPM | every 6 clocks |
| Firmware estimator ([D1651](../decisions/D1651-soft-keyboard-sync-and-firmware-midi-clock-tempo.md)) | `NS4_MIDI_CLOCK_FW=1` | 24.0..397.4 BPM | every accepted clock |

The clock phase and the synced delay time are limited to 30..300 BPM for every source (the plugin and `ns4 --tempo` write the tempo unclamped). The limits widen to 24.0..397.4 only once a clock command carries a tempo outside 30..300, which only the firmware estimator sends. The synth arpeggiator and LFO stay at 30..300.

The Modern UI reads `EXT` in place of `CLK` beside the BPM field while the follow setting is on and a tempo arrived in the last second (manual p.40; the hold time is ASSUMED), test `the_clock_reads_external_only_while_tempos_arrive_and_the_setting_is_on`. There is no clock page.
