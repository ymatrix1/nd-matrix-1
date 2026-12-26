### D1610. Stage unison lanes keep the voice channel's phases

- **Status:** accepted
- **Decided by:** the session agent, under the owner's instruction to decide and record. No default changes.
- **Context:** under `--synth-stage-unison` every note restarted its lanes on ASSUMED phases that cancel (5th Poly Arp Unison 3: -7 to -9 dB against Unison 0, LLE +0.9). The chip holds lane phases per voice channel and no later key restarts them ([synth-lane-phases](../research/synth-lane-phases.md)).
- **Decision:** with the OS update file, the single-oscillator stage lanes start from the channel's words, keep their phases across notes and run on while idle, also when `--synth-unison-sync` is on. Without the file, and with the switch off, nothing changes. The switch stays opt-in.
- **Why:** VERIFIED words and no restart; 5th Poly Arp is within 1 dB of the LLE at Unison 1 to 3. The first note on channel 0 is the same as with `--synth-unison-sync`.
- **Alternatives:** require `--synth-unison-sync` (wrong from the second note: +4.4 against -1.2 dB); random phases per note (invented); restart from the words on every note (the chip does not).
- **Impact:** 60 of 384 factory programs change with the switch on, none with the defaults. The engine takes the first free slot where the chip moves to the next channel, so later notes differ in beat phase (ASSUMED). Layers each take slot 0, so a layered program starts more coherent than on the chip. Against the LLE over the 60 programs: note 1 median level gap 7.1 to 5.4 dB and width 6.2 to 3.4 dB; note 2 mixed.
