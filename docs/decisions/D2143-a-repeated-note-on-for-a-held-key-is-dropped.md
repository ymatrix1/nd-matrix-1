### D2143. A repeated Note On for a held key is dropped

- **Status:** proposed 2026-12-31
- **Decided by:** this session; it takes effect when the owner accepts pull request 2143.
- **Context:** [Issue 2128](https://github.com/ymatrix1/nd-matrix-1/issues/2128): a MIDI adapter loses a Note Off and the note keeps sounding, also after the key is played again. The engine counted Note Ons per key, so one lost Note Off never cleared. The ARM drops a second Note On for a held key before the organ, piano and synth layers ([repeated-note-on](../research/repeated-note-on.md)).
- **Decision:** the engine drops a Note On (velocity above 0) for a key the channel already holds. The next Note Off releases it. Holds are flags, not counts. No opt-out.
- **Why:** it is what the firmware does, and the next release of the key then clears a stuck note.
- **Alternatives:** retrigger the note and keep a single hold (audible feedback on the second press, but the firmware starts nothing); keep the count and clear it on a timeout (no timeout can tell a long held note from a lost release); an opt-out that restores counting (it would restore the stuck note).
- **Impact:** app and plugin. A repeated Note On is silent, and overlapping notes of one pitch and channel end at the first Note Off. The same key from two sources on one channel is released by the first release. Checked on the ARM only, not on the LLE, so [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md) does not cover it.
