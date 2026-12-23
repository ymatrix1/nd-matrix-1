### D1359. Piano and synth delay time changes follow the PRU0 program, in the existing opt-ins

- **Status:** proposed (accepted on merge).
- **Decided by:** pending owner review.
- **Context:** D1342 ported the organ unit's cross-fade and left the piano and synth time change undecoded. The port's Analog glide on those units used the organ's 75 ms (`ASSUMED`).
- **Decision:** `delay_time_fade` cross-fades on every unit (50 ms). `delay_analog_fw` glides piano and synth with a pole of 8190/8192 a frame (94.3 ms). No new switch, both stay off.
- **Why:** The ARM writes the two times and the step into PRU0 data RAM, and the PRU program, executed in `tools/pru_emu.py`, gives the weight and the pole ([fx-delay-pru](../research/fx-delay-pru.md)).
- **Alternatives:** A separate switch for piano and synth (rejected: same behaviour as the organ fade). Keep 75 ms until a recording (rejected: the word the ARM writes and the program give 94 ms).
- **Impact:** `fx/fw_delay_fade.rs`, `fx/fw_delay_analog.rs`, `tools/pru_emu.py`, `tools/pru_delay.py`. Default render unchanged.
