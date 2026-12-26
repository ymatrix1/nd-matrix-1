### D1576. The piano oracle carries To Rotary through an opt-in loop of its own

- **Status:** accepted.
- **Decided by:** research task.
- **Context:** The piano oracle reads the piano chip at its layer bus under the assumed routing. It loaded no PNO chip, so a piano layer on the amp type "To Rotary" left the FX cores on their rotary bus and never came back: Rotor Clav and Rotor EP were silent.
- **Decision:** `lle_engine_run --fx-to-rotary` connects the FX bus to PNO core 1 and returns the Leslie through PNO core 2's organ words (`nord_lle::rotary_loop`). Default off. The census passes it only for piano-only To Rotary programs and only with `NS4_LLE_TO_ROTARY=1`.
- **Why:** The bus, its two rings and the routine that reads them are in the images (`docs/research/lle-piano-to-rotary.md` s1), and the ARM's recall sets the Leslie sends itself. A separate hook leaves the firmware routing, where mixed piano and synth work is open (`ns4-87q2`), untouched.
- **Alternatives:** Adding the bus to `fw_route` (not done: piano there reads the SMP units, which stay near silent, `ns4-fsp1`). Summing the FX bus to the host without the Leslie (rejected: it is not what the firmware does). Running it for every piano program (rejected: two more chips per run for programs that never use the bus).
- **Impact:** `nord_lle::rotary_loop`, `lle_engine_run`, `tools/lle_to_rotary.py`. The `piano_to_rotary` census flag stays. The wiring of this transmitter to this receiver is ASSUMED.
