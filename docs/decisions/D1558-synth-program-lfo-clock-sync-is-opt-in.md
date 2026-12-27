### D1558. A program's Synth LFO can follow the Master Clock (opt-in)

- **Status:** accepted 2026-12-26 for the opt-in switch; the default flip is not decided.
- **Decided by:** the merge of pull request 1558. Making it the default is the repo owner's call (D22) and has not been made.
- **Context:** D1286 put the program's Master Clock sync behind `--synth-fw-lfo-gen`. Factory A:17 Dual Gates syncs both filter LFOs and plays them free by default ([video-presets-a17-a36](../research/video-presets-a17-a36.md)).
- **Decision:** `--synth-lfo-clock` (`SynthLayer::lfo_program_clock`, off) applies the division `floor(17 raw / 128)` without the generator. Only the rate follows the clock.
- **Why:** The division law is verified against the firmware on all 128 values ([synth-lfo-law](../research/synth-lfo-law.md)). The default stays until the owner has heard it: the firmware also locks the phase to the clock grid, no LLE or firmware render of the changed LFO was compared, the D22 17-clip guard was not run, and the A:17 video check is weak (only the 0.5 s period clearly agrees: video 0.500 / 0.250 / 1.000 s, with the switch 0.500 / 1.000 / 2.000 s).
- **Alternatives:** On by default (the first version of this pull request; left to the owner). Flip the whole generator (rejected: it also changes waves, S&H and smoothing, which this evidence does not cover).
- **Impact:** Default render unchanged. A new LFO Rate or Sync off frees a program's synced LFO (ASSUMED, a project choice); this matters only with this switch or `--synth-fw-lfo-gen`. With the switch, 7 of 384 factory programs render differently (`program_sweep --frames 96000`, v1.66 bank and OS file, measured on `main` `1d625845`; no new NaN, silence or clamping):

| Program | RMS change, dB | Peak change, dB |
|---|---|---|
| A `Dual Gates` | -0.48 | -0.35 |
| B `Unity Whl` | -0.41 | -0.80 |
| C `Syn Flute` | +0.03 | +0.03 |
| E `Helium Whl` | -0.02 | -0.98 |
| F `5th Poly Arp` | -0.09 | -0.38 |
| F `Gravity Whl` | +0.34 | +0.87 |
| F `ScissorSplit Whl` | -2.25 | -1.30 |
