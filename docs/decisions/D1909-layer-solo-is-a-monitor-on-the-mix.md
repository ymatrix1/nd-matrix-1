### D1909. Layer SOLO is a monitor on the mix, not a change of the layer switches

- **Status:** accepted.
- **Decided by:** implementation task (bean ns4-mgst).
- **Context:** Manual p.15 and p.42 give a SOLO button that lets one layer be heard. The app only had section `S` chips, which switch layers off and therefore change what STORE sees.
- **Decision:** `Stage4Engine::set_layer_monitor` mutes the other layers at the mix with a 5 ms fade. They keep playing. A `SOLO` chip in the ribbon follows the last pressed layer button; SOLO, Escape or a program load leave it. Standalone app only. The section chips stay.
- **Why:** The program stays untouched and held notes come back on leaving. The engine renders bit-identically until the chip is pressed.
- **Alternatives:** Switch the other layers off and restore them (rejected: STORE and both Layer Scenes would have to be guarded, and held notes would be lost). Add a host parameter for the plugin (rejected: a monitor state is not part of a session).
- **Impact:** New engine module and `ProgramEdit::LayerMonitor`. The fade length is ASSUMED. The hardware's behaviour for FX tails and the shared rotary while soloing was not measured: muted layers stop feeding the shared reverb and rotary.
