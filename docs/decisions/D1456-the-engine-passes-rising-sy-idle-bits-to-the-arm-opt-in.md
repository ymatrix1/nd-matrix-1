### D1456. The engine passes rising SY idle bits to the ARM, opt-in

- **Status:** proposed.
- **Decided by:** implementation task.
- **Context:** the ARM reads the SY idle voice mask `DM(0x92196..7)`. The engine answers from a model driven by the ARM's own state messages, so a voice the DSP ends itself stays busy for the ARM.
- **Decision:** `--sy-voice-free` (`LleEngine::set_sy_voice_free`, default off) reads the SY node's mask after each tick and marks idle in the model every voice whose bit went from 0 to 1. The first non zero mask is the baseline. The rule is `ASSUMED`.
- **Why:** the engine runs the ARM tick before the DSP passes, so right after a PREPARE message the live mask still reads idle. Only a rising bit says the DSP has finished with a voice since the last read.
- **Alternatives:** copy the mask as a level (rejected: it frees a voice the ARM has just prepared); answer the ARM's read from the live core (needs ARM and SY interleaved inside a tick, not built); keep the message model alone (the default).
- **Impact:** `nord-lle` `sy_voice_free.rs`, `DspReturn::sy_voices_freed`, `lle_engine_run`, `docs/specs/lle-engine.md`. No digest changes while off. A voice prepared and ended between two reads shows no edge. No freed sample voice has been observed on real images.
