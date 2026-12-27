### D1816. MIDI learn bindings override the firmware CC map

- **Status:** accepted
- **Decided by:** project owner (the task asks for the override and the source kinds); details below by the agent
- **Context:** Most users play with a generic controller. The engine only answers the Stage 4 CC map.
- **Decision:** `nord_core::midi_learn` holds user bindings. A message that matches one is not passed to the engine; every other message keeps the firmware meaning. One binding per control, one source may drive several, at most 128. CC120..127 are never bound. A Program Change binding flips the control between its two ends.
- **Why:** Passing a bound message on would move two controls at once. Channel mode messages must stay able to stop stuck notes. A Program Change carries no value, so it can only act as a button.
- **Alternatives:** Run both the binding and the firmware map (two controls move); Program number as a value (useless with pad buttons); a `HashMap` shared with the audio thread (needs a lock or an allocation to update).
- **Impact:** Spec `midi-and-control.md` section 6. No change to audio or behaviour until the hosts wire it in.
