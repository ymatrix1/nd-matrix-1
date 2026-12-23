### D1311. Synth vibrato follows the ARM's depth and delay laws as an opt-in

- **Status:** accepted
- **Decided by:** agent, under the owner's task "port each as a default-off switch"
- **Context:** 66 factory programs use synth vibrato. Depth (92 cents at full) and fade-in (0.45 s) came from one public video. The ARM sends one depth parameter and, for `DLY`, two words from tables indexed by the delay ([synth-vibrato-law](../research/synth-vibrato-law.md)).
- **Decision:** `--synth-vibrato-law` (default off) swings `floor(127 raw / 50) / 128` semitones, lets `WHL` ignore the Amount, fades `DLY` over the ARM's 0.17 to 0.85 s and restarts the fade on every change of the sounding note. The fade time is a four-coefficient fit (max error 0.1 ms), not the tables. `measured_laws` does not rescale the depth under the switch.
- **Why:** The depth matches the LLE to 0.03 cent and the fade to 0.1 ms of the ARM words. The video differs by 5 to 7 % with no known cause, so the default does not change.
- **Alternatives:** Make it the default now (owner's call; no hardware check). Keep the video fit and only change the fade (leaves the depth 7 % off the firmware). Track the two tables (D128 forbids it).
- **Impact:** Default renders are unchanged. `PED` and a non-default aftertouch setting stay unported.
