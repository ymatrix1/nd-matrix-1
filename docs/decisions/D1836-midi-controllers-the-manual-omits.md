### D1836. Controllers the manual does not describe follow the firmware

- **Status:** accepted 2026-12-27
- **Decided by:** the repository owner approved the work on 2026-12-27 ("I approve everything you recommend" (translated from Portuguese), on the orchestrator's table of blocked work, which recommended finding the behaviour the manual does not describe). On 2026-12-27 the owner was offered "on by default with an opt-out" or "opt-in", with on by default recommended, and answered "You can follow your recommendation" (translated from Portuguese).
- **Context:** the booted ARM acts on CC 10, 45, 46, 58, 78, 106 and 111. The manual omits them or prints other meanings for them, and the engine ignored all seven ([undocumented-midi-cc](../research/undocumented-midi-cc.md)).
- **Decision:** the engine acts on them by default, with the firmware's value laws. `--legacy-midi-cc` (and `--legacy-all`) ignores them. Synth and amp controllers reach every layer, as CC59 / CC60 do (`ASSUMED`: the firmware writes the focused layer).
- **Why:** the mapping and the laws are read from the running firmware. Nothing changes until such a controller arrives.
- **Alternatives:** opt-in (the player would not find it); follow the manual's numbers for CC45 / 46 (contradicts the firmware); wait for a layer focus state (keeps the controllers dead).
- **Impact:** a saved MIDI part that sends these numbers now changes the sound. No render without them changes: CC10 at 64 is bit identical (test `cc10_silences_one_side_of_both_output_pairs_and_centre_is_exact`).
