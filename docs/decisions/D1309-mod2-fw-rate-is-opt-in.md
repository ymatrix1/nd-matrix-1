### D1309. Mod 2 at the DSP frame rate is opt-in

- **Status:** accepted
- **Decided by:** task brief (port or correct, always opt-in)
- **Context:** The Mod 2 stages run at 48 kHz with filter and all-pass words meant for 43,402.34 Hz, so their corners sit 1.106 times high ([fx-mod2-fw-rate](../research/fx-mod2-fw-rate.md)).
- **Decision:** `FirmwareFx::mod2_fw_rate` (`--fx-mod2-fw-rate`) runs the stages at 43,402.34 Hz behind the amp's rate converter. Off by default and not in `ALL`.
- **Why:** At the frame rate every word runs as the firmware holds it. It costs 36 frames of latency on that layer and has no hardware recording yet.
- **Alternatives:** Refit each filter word to 48 kHz (a second set of laws that no oracle checks). Make it the default (changes audio and latency without a listening test).
- **Impact:** Default output is unchanged. With the switch, a layer with Mod 2 is 0.75 ms later and its dry signal passes the converter.
