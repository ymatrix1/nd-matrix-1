### D1259b. The Clav rockers are a sample DSP filter, read from the OS file, opt-in

- **Status:** accepted 2026-12-23.
- **Decided by:** task from the repository owner (the Clav rocker modes, audio-remaining row 22).
- **Context:** The Clav timbre modes `0, 1, 4, 5, 8, 9, 0xC, 0xF` have no gain tables and change no note-on word (D209, OQ74).
- **Decision:** `--firmware-piano-timbre` plays, on class 4 sounds, the eleven biquads of the mode's ROM row on the layer mix. The row is read at run time from the user's OS update file (`NS4_WAVE_TABLES`), moved from 43,402.34 Hz to the host rate. Without the file the engine contour stays. The table is read when the engine is built (`Stage4Engine::reserve_audio_stages`, as for the synth cabinets, D1248), so a host that moves the switch on the audio thread reads nothing and takes no lock.
- **Why:** The ARM sends exactly that row to the sample DSP (8 modes x 4 layers, `tools/arm_piano_timbre.py filter`). The word order is the only one stable for all 96 non-unity sections of the table ([piano-timbre-gain](../research/piano-timbre-gain.md) s7). Table words are not committed (D128).
- **Alternatives:** Fit curves by ear (rejected: the firmware holds them). Commit the coefficients (rejected: D128). A new CLI flag (rejected: it is the same hardware control as D209).
- **Impact:** Changes only opt-in renders of Clav programs with the OS file. No default change (D22). No audio oracle: the LLE has no IIR accelerator. The filters of the generic and Electric modes of the same table are D1259c.
