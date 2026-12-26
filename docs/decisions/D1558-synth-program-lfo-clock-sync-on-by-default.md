### D1558. A program's Synth LFO follows the Master Clock by default

- **Status:** proposed 2026-12-24 (the owner decides, D22)
- **Decided by:** open until the pull request is merged. The repo owner's standing approval, as recorded in [D1594](D1594-piano-key-up-and-dyn-comp-law-are-default.md) and relayed by a coordinating session, is "pode ir dando flip no q for validado contra firmware" (flip what is validated against the firmware), and later flips may skip the 17-clip guard ("Flips sem os clipes", [D1467](D1467-the-native-default-follows-the-firmware-flip-batch-2.md)). Neither sentence names this switch; applying them here is a reading that the merge confirms or rejects.
- **Context:** D1286 put the program's Master Clock sync behind `--synth-fw-lfo-gen`. Factory A:17 Dual Gates syncs both filter LFOs and played them free ([video-presets-a17-a36](../research/video-presets-a17-a36.md)).
- **Decision:** `SynthLayer::lfo_program_clock` (on) applies the division `floor(17 raw / 128)` without the generator. `--legacy-synth-lfo-clock` turns it off. Without the generator only the rate follows the clock.
- **Why:** The division law is verified against the firmware on all 128 values ([synth-lfo-law](../research/synth-lfo-law.md)). A stored sync flag is program data, not a sound model. Only the rate is validated: the free running phase and the analytic waves are what the default already did ([D1314a](D1314a-every-verified-switch-is-the-default.md) does not count those), while the firmware also locks the phase to the clock grid. No LLE or firmware render of the changed LFO was compared. The A:17 video check is weak: only the 0.5 s period clearly agrees (video 0.500 / 0.250 / 1.000 s, after 0.500 / 1.000 / 2.000 s).
- **Alternatives:** Flip the whole generator (rejected: it also changes waves, S&H and smoothing, which this evidence does not cover). Keep it opt-in (rejected: synced programs play at a wrong tempo).
- **Impact:** A new LFO Rate or Sync off frees the LFO (ASSUMED, a project choice). Narrows D1286's "default render is unchanged" for synced programs. `render_hash` writes identical output with `main` and with this change (Linux x86_64, `main` at `1d625845`). The D22 17-clip guard was not run. 7 of 384 factory programs render differently (`program_sweep --frames 96000`, v1.66 bank and OS file, default against `--legacy-synth-lfo-clock`, on the branch merged with `main` `1d625845`; no new NaN, silence or clamping):

| Program | RMS change, dB | Peak change, dB |
|---|---|---|
| A `Dual Gates` | -0.48 | -0.35 |
| B `Unity Whl` | -0.41 | -0.80 |
| C `Syn Flute` | +0.03 | +0.03 |
| E `Helium Whl` | -0.02 | -0.98 |
| F `5th Poly Arp` | -0.09 | -0.38 |
| F `Gravity Whl` | +0.34 | +0.87 |
| F `ScissorSplit Whl` | -2.25 | -1.30 |
