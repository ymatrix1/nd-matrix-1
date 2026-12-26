### D1651. Soft keyboard sync and the firmware MIDI clock tempo

- **Status:** proposed 2026-12-26; merging the PR accepts it.
- **Decided by:** open: the owner.
- **Context:** [needs-hardware-from-firmware](../research/needs-hardware-from-firmware.md) marks both as answered by the firmware. The engine restarted the clock only for `Hard`, and took a one beat mean of an external clock clamped to 30..300 BPM ([D1573](D1573-external-midi-clock-extern-arp-and-clav-rocker.md)).
- **Decision:** `Soft` restarts under the existing opt-in `--pump-clock-kbd-restart`. The firmware tempo estimator is a new opt-in, `NS4_MIDI_CLOCK_FW=1`, in the standalone app. Neither changes a default. Both are checked against the booted ARM by `tools/arm_master_clock.py` ([master-clock-fw](../research/master-clock-fw.md)).
- **Why:** The estimator settles three times faster on a tempo step (8 clocks against 24), but with 2 ms port jitter its snap gives up to 10.1 BPM error against 0.94 BPM. The keyboard's own timestamps are not the host's, so the owner should choose.
- **Alternatives:** estimator on by default with an opt-out (jitter risk on desktop MIDI ports); port the phase servo too (the engine has no position to follow yet); a CLI flag or menu item (`main.rs` is held by an open PR).
- **Impact:** `midi_clock/fw.rs`, `engine/clock_sync.rs`, `audio/io.rs`; the clock and delay limits stay 30..300 BPM for every source until the estimator sends a tempo outside them, then widen to 24.0..397.4 (`Stage4Engine::set_clock_tempo`), so a host tempo outside 30..300 behaves as before. No golden or render changes with the switches off.
