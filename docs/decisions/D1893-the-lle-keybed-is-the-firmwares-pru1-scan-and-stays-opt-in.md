### D1893. The LLE keybed is the firmware's own PRU1 scan, and stays opt-in

- **Status:** proposed
- **Decided by:** agent (`ns4-lla2` task)
- **Context:** The engine sent key events as MIDI bytes. PRU1 was found to scan the keybed and the ARM to compute velocity from the contact times ([keybed-pru1](../research/keybed-pru1.md)).
- **Decision:** Run the firmware's PRU1 program in the harness and model only what is outside the SoC (the contacts on the port and the event that paces the scan). `Machine::attach_keybed` / `lle_engine_run --keybed` turn it on; the default stays the MIDI route.
- **Why:** Velocity, the key mask and the start countdown then come from firmware code. One key gives the same DSP words as the MIDI route and the capture. Off by default keeps the boot and message digests of existing runs and golden pins.
- **Alternatives:** Write the matrix straight into ARM SRAM in a native model (rejected: it would restate the program's layout and mask). Run the keybed by default (rejected for now: the scan event rate is assumed, and eight simultaneous keys differ from the MIDI route in scan order). Keep hand-made words (rejected).
- **Impact:** `nord_arm::pru` holds the PRU interpreter for both PRUs. Extends [D370](D370-the-uart2-key-model-is-midi-and-needs-no-keybed-frame-ns4.md), whose MIDI route stands, and replaces the "no keybed route" part of [D271](D271-uart2-is-a-midi-rate-uart-with-a-full-midi-parser-and-no.md).
