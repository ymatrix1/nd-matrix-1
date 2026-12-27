### D1763. A pedal noise voicing fitted to a Stage 4 video is opt-in

- **Status:** proposed.
- **Decided by:** not decided yet. The owner chooses after listening.
- **Context:** The default pedal noise (D1424) was chosen by ear and the Salamander voicing (D1518) follows a sample library. The owner asked to get as close to the original as possible by synthesis, using spectral analysis (2026-12-26, relayed by the coordinating session), and to fit to the cleaner audio of a second video (2026-12-27). Two Stage 4 Triple Pedal 2 videos play the same pedal samples; a phone video gives the level against a chord.
- **Decision:** Add `--video-pedal-noise` (`PianoLayer::set_video_pedal_noise`): four stereo sounds (hard, medium and soft press, release) derived by `tools/pedal_noise_fit.py`, chosen by pedal speed. Off by default and not part of `--firmware-all`. Only derived numbers are committed (D20).
- **Why:** These are the only measurements of the instrument's own pedal sounds so far, but compressed third-party videos are too weak to replace a sound the owner chose.
- **Alternatives:** Change the default (rejected: not asked for). Play or cut the recorded audio (rejected: third-party audio, D20). Retune the shared 12-mode model (rejected: it cannot ring for seconds at these frequencies). Model the foot and pedal mechanics (rejected: they are the room, not the keyboard).
- **Impact:** Default and Salamander renders unchanged. With the switch, a normal foot press is quiet, and a switch pedal gets the loud thud and release every time. Constants are EMPIRICAL; the travel of the medium press, the crossfade and the release damping are ASSUMED. Limits: [piano-pedal-noise-compare](../research/piano-pedal-noise-compare.md) s5.
