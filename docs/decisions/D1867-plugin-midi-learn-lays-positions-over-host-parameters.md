### D1867. Plugin MIDI learn lays controller positions over host parameters

- **Status:** accepted
- **Decided by:** the agent; the project owner can change it in review.
- **Context:** A bound controller must work in a DAW with the editor closed. MIDI arrives on the audio thread, and nih-plug offers no way to set a host parameter from there.
- **Decision:** The audio thread stores the controller's position per bound control. The block sync uses it instead of the parameter until the parameter moves or a program loads. An open editor writes it to the parameter.
- **Why:** It works with the editor closed, stays allocation-free, and the host keeps the last word.
- **Alternatives:** Apply only through the editor (the controller is dead with the window closed); patch nih-plug to set parameters from the audio thread (a fork to maintain); write the engine directly (the block sync undoes it).
- **Impact:** `nord-plugin/src/midi_learn.rs`, `core_sync.rs`. Spec `midi-and-control.md` 6.3. A controller position is not saved with the project only if the editor never wrote it.
