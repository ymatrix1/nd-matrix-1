### D1998. Piano keys without a damper ring on by default

- **Status:** accepted 2026-12-28.
- **Decided by:** the owner, on condition that the pull request passes review ("approve if it passes", given in the orchestrating session's chat and relayed by it; not heard directly by the porting session). The rule is verified on the ARM and its input is a file byte. `render_hash` is unchanged; the D22 clip guard was not run (the clips are local to the owner).
- **Context:** Issue 1977. The engine damped every key at a release; the firmware does not damp the keys from the sound's byte `0x439` up.
- **Decision:** A release, damper lift or sostenuto lift of such a key leaves the note ringing, with no key-up sample. Under the damper pedal it stays pedal held (D282). PANIC, All Notes Off with no pedal down, Undo / Redo snapshots and layer copies damp it; a key still held is left alone. In the plugin, All Sound Off and a host Choke damp it even under a pedal. `--legacy-piano-top-dampers` restores the old sound.
- **Why:** `tools/arm_piano_top_keys.py` matches on three sounds, and the LLE tail at key 96 matches within 0.1 dB ([piano-top-keys](../research/piano-top-keys.md)).
- **Alternatives:** Opt-in (rejected: the old default is audibly wrong and the input is read from the user's own file). A fixed key number (rejected: it differs by sound).
- **Impact:** Acoustic pianos, Wurlitzers and one harpsichord ring on at the top. Sounds without the byte, SFZ and synthetic sounds are unchanged.
