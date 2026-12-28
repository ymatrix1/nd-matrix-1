### D1879. Preset and Live Program Change is opt-in

- **Status:** accepted
- **Decided by:** agent session for `ns4-mnga`
- **Context:** The manual (p.56-57) has Program Change on the Synth, Piano and Organ preset banks (MSB 2-4) and on Live slots. The app queued the received requests and did not act on them, and sent nothing for presets.
- **Decision:** A Settings > MIDI switch, "Preset and Live Program Change", off by default, turns on receiving preset banks and sending preset and Live Program Changes. A preset asked for over MIDI is loaded with its layers off when its section is off. A preset location is `LSB * 128 + program`.
- **Why:** The behaviour comes from the manual text only, with no firmware or LLE check, so the default does not change. The existing `PC Ext` menu item already defaults to Send & Receive, so it cannot serve as the opt-in.
- **Alternatives:** Follow `PC Ext` alone (changes the default); a flag on the engine load instead of switching the preset's layers off (a new path through the undo and panel mirror code).
- **Impact:** `host_requests.rs`, `preset_load.rs`, `nav.rs`, `modern_ui` preferences (`preset_pc`). Spec `midi-and-control.md` 2b. Switching a section on after such a load does not restore the preset's layer choice (`ASSUMED`).
