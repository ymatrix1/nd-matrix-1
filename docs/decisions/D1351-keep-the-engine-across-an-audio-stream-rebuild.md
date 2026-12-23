### D1351. Keep the engine across an audio stream rebuild

- **Status:** accepted.
- **Decided by:** implementation of the owner's buffer size request (PR #1351).
- **Context:** The standalone built its engine inside the CPAL stream builder, so reopening the stream for a new buffer size would reset the loaded program, unsaved edits and all other engine state.
- **Decision:** The stream closure owns the `AudioCallback` through a holder that hands it back on request (atomic flag, preallocated one-slot channel) or when the closure is dropped. The next stream takes it over. A change that would need a new engine (other sample rate) is not applied live: the running stream stays and the UI says the size applies at the next start. Start-up order is `--audio-buffer`, saved `audio_buffer_frames`, driver default.
- **Why:** The buffer size changes live with no lock, allocation or I/O on the audio path.
- **Alternatives:** A mutex around the engine (rejected: lock on the audio path). Rebuild and replay the control thread's shadow engine (rejected: the shadow has no held voices, tails or loaded samples). `Drop` alone (rejected: cpal 0.15.3 on CoreAudio never drops the closure of a non-default device). Apply only at the next start (rejected: not needed).
- **Impact:** `audio/{output,handoff,buffer_ui}.rs`, `modern_ui.json`, [gui-audio](../specs/gui-audio.md). An output device change at the same sample rate keeps the engine too.
