### D1763. A pedal noise voicing fitted to a Stage 4 video is opt-in

- **Status:** proposed.
- **Decided by:** not decided yet. The owner chooses after listening.
- **Context:** The default pedal noise (D1424) was chosen by ear and the Salamander voicing (D1518) follows a sample library. The owner asked to get as close to the original as possible by synthesis, using spectral analysis of a Stage 4 video (2026-12-26, relayed by the coordinating session). The video holds a loud thud made by toggling the pedal type, with no foot on the pedal, and quiet foot events that are mostly the pedal's mechanics.
- **Decision:** Add `--video-pedal-noise` (`PianoLayer::set_video_pedal_noise`): 64 partials and 32 noise bands derived from the thud by `tools/pedal_noise_fit.py`. Pedal up is silent and damps them. A jump of the pedal value plays the thud; a foot is 44 dB quieter. Off by default and not part of `--firmware-all`. Only derived numbers are committed (D20).
- **Why:** It is the only measurement of the instrument's own pedal sound so far, but one phone recording is too weak to replace a sound the owner chose.
- **Alternatives:** Change the default (rejected: not asked for). Play or cut the recorded audio (rejected: third-party audio, D20). Retune the shared 12-mode model (rejected: it cannot ring for seconds at these frequencies). Model the foot and pedal mechanics (rejected: they are the room, not the keyboard).
- **Impact:** Default and Salamander renders unchanged. With the switch, a switch pedal gets the loud thud on every press, and a foot press is close to inaudible. Constants are EMPIRICAL; the speed law and the release damping are ASSUMED. Limits: [piano-pedal-noise-compare](../research/piano-pedal-noise-compare.md) s5.
