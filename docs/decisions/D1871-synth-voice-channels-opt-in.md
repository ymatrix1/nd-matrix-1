### D1871. Stacked synth layers take the firmware's voice channels, opt-in

- **Status:** proposed
- **Decided by:** the session agent, under the task to port what the firmware settles. No default changes.
- **Context:** the engine starts every layer on its own slot 0, so identical layers are coherent. The firmware gives each poly layer of a key its own voice, and each voice channel has its own start phases ([synth-voice-channels](../research/synth-voice-channels.md)).
- **Decision:** `--synth-voice-channels` hands poly Analog layers channels counted across A, B and C, never used first. The note starts from that channel's phase words, main oscillator included.
- **Why:** VERIFIED allocation and words. Against the LLE over 37 changed programs the median score goes from 1.52 to 1.48 (8 better, 3 worse).
- **Alternatives:** default on (the D22 guard was not run, and the gain is not uniform); offset each layer by a fixed phase (invented).
- **Impact:** renders change only with the switch and an OS update file. Mono, Legato, arpeggiator, FM, WAVE and SAMPLES layers are unchanged.
