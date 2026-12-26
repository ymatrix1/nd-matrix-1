### D1763. A pedal noise voicing fitted to a Stage 4 video is opt-in

- **Status:** proposed.
- **Decided by:** not decided yet. The owner chooses after listening.
- **Context:** The default pedal noise (D1424) was chosen by ear and the Salamander voicing (D1518) follows a sample library. The owner asked whether a video of a Stage 4 can bring the noise closer to the instrument. It holds a loud thud made by toggling the pedal type, with no foot on the pedal, and quiet foot presses and releases about 35 dB under a chord.
- **Decision:** Add `--video-pedal-noise` (`PianoLayer::set_video_pedal_noise`): a modal fit of the thud for pedal down and a short burst for pedal up. Off by default and not part of `--firmware-all`. A jump of the pedal value plays the thud; a pedal that travelled 70 ms or more is 35 dB quieter. No audio is committed.
- **Why:** It is the only measurement of the instrument's own pedal sound so far, but one phone recording is too weak to replace a sound the owner chose.
- **Alternatives:** Change the default (rejected: not asked for). Play the recorded audio (rejected: third-party audio). Refit the constants of the shared model (rejected: it cannot ring for seconds at these frequencies).
- **Impact:** Default and Salamander renders unchanged. With the switch a switch pedal gets the loud thud on every press. Constants are EMPIRICAL, with the speed law between a jump and a foot ASSUMED. Limits: [piano-pedal-noise-compare](../research/piano-pedal-noise-compare.md) s5.
