### D1493. The engine fetches the DSP computed words the ARM reads, opt-in

- **Status:** proposed.
- **Decided by:** implementation task.
- **Context:** the engine's DSP to ARM answers came from the SY mask model and from the words the ARM had sent. A word only the DSP writes (the Master Clock position, the note-on peeks) read 0 or was not answered, and each one needed a hand listed feed.
- **Decision:** `--live-return` (`LleEngine::set_live_return`, default off) remembers every word the ARM reads and never wrote, and copies it from the core that owns `(comm, core)` after each tick. The ARM's own writes win and the SY voice masks keep their model. It is an `ASSUMED` stand-in for the synchronous SPI read.
- **Why:** it serves reads nobody listed, with no firmware address beyond the read routines, and the rule cannot overwrite a value the DSP has not processed yet. On OS v1.68 it finds the two Master Clock words and gives the same digest as the hand listed feed.
- **Alternatives:** let the live core override the ARM's writes (rejected: a stale core value would replace a command not yet processed); read the core from inside the ARM hook (needs ARM and SY interleaved inside a tick, not built); keep hand listed feeds only.
- **Impact:** `nord-arm` `dsp_live.rs` and `dsp_return.rs`, `nord-lle` `live_return.rs` and `return_feed.rs`, `lle_engine_run`, `docs/specs/lle-engine.md`. No digest changes while off. One tick of latency; a word the DSP changes after the ARM wrote it stays as written.
- **Later:** D2033 turns the layer on by default in `lle_engine_run` (the library stays off) and resolves FX reads.
