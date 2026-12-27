# Master Clock: keyboard sync Soft and the external clock tempo in the firmware

- **Checked:** 2026-12-26
- **Sources (local, never committed):** OS v1.66 update, unpacked with `ns4 inspect`; the booted ARM harness (`tools/arm_screens.py`); `tools/arm_master_clock.py`. Leads: [needs-hardware-from-firmware](needs-hardware-from-firmware.md).
- **Question:** what exactly do `Soft` keyboard sync and an external MIDI clock do, so they can be ported?

## Check

```bash
uv run --with unicorn --with capstone --with pillow python -I tools/arm_master_clock.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin
```

Run 2026-12-26: `keyboard sync: 96 cases, 0 differ`, `external clock: 730 clocks, 0 differ`.

## Keyboard sync (`0xC023B3DC`, `0xC023CB40`)

| Fact | Status |
|---|---|
| The last key up hook keeps the Master Clock position | VERIFIED (run) |
| `Hard` (2) zeroes the position on the first key down | VERIFIED (run) |
| `Soft` (1) does so only if `abs(position - kept)` is at least `0x80000` (one beat of the 24 bit word; 32 beats wrap) | VERIFIED (run, both sides of the bound) |
| No restart while both flags `+0x58` and `+0x5A` of the external clock object are set | VERIFIED (run of the four flag pairs) |
| The clock handler sets those flags when it follows a clock | VERIFIED (run) |
| A note held by a pedal moves the kept position to the pedal release | ASSUMED (the caller of the hook was not traced) |

## What a `Hard` restart reaches (2026-12-27)

`tools/arm_master_restart.py`, programs `Calling Whl` (synced LFO) and `Smooth Lead`, Synth A patched to an Up arpeggio from the Master Clock.

| Fact | Status |
|---|---|
| The restart (`0xC0243F54`) calls `0xC023C690` on the master phase object and resets the objects registered there: the three arpeggiator pattern players and nothing else (`+0xEC` holds none) | VERIFIED (run: `listeners`; listing) |
| Against sync Off, a first key adds three DSP messages that move the PNO position word to a fresh one (`0xB0162`, `0xB0166`, `0xB0167`). `Calling Whl` also differs in one PNO core 2 word, `0xC1DCD`, whose role is not identified | VERIFIED (run: `messages`) |
| Nothing is sent to the synth chips or to the FX chip: no LFO and no delay is restarted | VERIFIED (run), for these two programs |
| The arpeggio takes its first step at the key (0.08 to 0.38 ms after it); with sync Off it joins the running grid (6 to 88 ms) | VERIFIED (run; the fed position is restarted with the firmware's call, as the DSP word is ASSUMED to) |

```bash
uv run --with unicorn --with capstone --with pillow python tools/arm_master_restart.py target/fw_unpacked/bank0_CODE.bin \
    target/fw_unpacked/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --program CallingWhl.ns4p
```

The engine ports the arpeggiator part under the same opt-in as the clock word (`SynthLayer::master_clock_restarted`): a layer whose arpeggiator or Gate runs from the Master Clock goes to step 0; LFOs are left alone. The FX stages that read the position word (PUMP, the clocked Mod 1 types) follow the word itself.

## External clock tempo (`0xC023D914`)

Intervals are in ticks of the 24 kHz counter; BPM = `60000 / average`.

| Step | Rule (all VERIFIED by the run) |
|---|---|
| Accept | `151..=2499` ticks (397.4 to 24.0 BPM). Anything else changes nothing |
| Outlier | longer than 1.1 or shorter than 0.91 times the average: use the median of the last three accepted intervals |
| Average | `0.04 * used + 0.96 * average`; 500 (120 BPM) after boot; kept while the clock is stopped |
| Snap | after 8 clocks in a row, each within 10 % of the one before: if the average is more than 5 % from the first of them, take that interval |

Not ported: the phase servo that follows the clock position, the stale timestamp test and a hold-off before averaging.

## Old and new follower (simulated, `Estimator` against the one beat mean)

| Case | One beat mean (default) | Firmware law |
|---|---|---|
| Step 120 to 90, 120 to 140, 90 to 200 BPM: clocks to within 0.5 BPM | 24 | 8 |
| 120 BPM, 0.5 ms uniform jitter: largest error | 0.24 BPM | 0.13 BPM |
| 120 BPM, 2 ms uniform jitter: largest error | 0.94 BPM | 10.1 BPM (the snap takes one jittered interval) |
| 25 / 320 / 397 BPM | 30 / 300 / 300 (clamped) | 25.0 / 319.98 / 396.95 |

## Implications

- `NS4_MIDI_CLOCK_FW=1` selects the firmware law in the standalone app (`midi_clock/fw.rs`). Off by default: on a jittery port the snap is visibly worse.
- `Soft` runs under the same opt-in as `Hard` (`--pump-clock-kbd-restart`).

## Follow-ups

1. The synth arpeggiator and LFO still clamp the Master Clock to 30..300 (`synth/perf.rs`, `synth/fw_lfo.rs`; open PR 1558 edits them).
2. Panel dial maximum 240 instead of 300 (`panel/bay_program/clock.rs`; open PRs 1617 and 1427 edit it).
3. The engine does not know when an external clock drives it, so it still restarts then.
