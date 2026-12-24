### D1558. A program's Synth LFO follows the Master Clock by default

- **Status:** proposed 2026-12-24 (the owner decides, D22)
- **Decided by:** open until the pull request is merged.
- **Context:** D1286 put the program's Master Clock sync behind `--synth-fw-lfo-gen`. Factory A:17 Dual Gates syncs both filter LFOs and played them free ([video-presets-a17-a36](../research/video-presets-a17-a36.md)).
- **Decision:** `SynthLayer::lfo_program_clock` (on) applies the division `floor(17 raw / 128)` without the generator. `--legacy-synth-lfo-clock` turns it off. Without the generator only the rate follows the clock.
- **Why:** The division law is verified on all 128 values ([synth-lfo-law](../research/synth-lfo-law.md)) and the A:17 rhythm then matches the video in 800 to 5000 Hz. A stored sync flag is program data, not a sound model.
- **Alternatives:** Flip the whole generator (rejected: it also changes waves, S&H and smoothing, which this evidence does not cover). Keep it opt-in (rejected: synced programs play at a wrong tempo).
- **Impact:** 7 of 384 factory programs render differently. A new LFO Rate or Sync off frees the LFO. Narrows D1286's "default render is unchanged" for synced programs.
