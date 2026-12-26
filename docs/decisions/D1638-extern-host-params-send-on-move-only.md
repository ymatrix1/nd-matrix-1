### D1638. Extern host parameters send only when moved in Extern mode
- **Status:** proposed
- **Decided by:** open
- **Context:** The Extern layer sends (CC VAL 1 / 2, Program) became host parameters (`midix_cv1_n`, `midix_cv2_n`, `midix_prg_n`). A plugin writes all of them into the engine on every block and on every rebuild.
- **Decision:** A CC value or Program is transmitted only when it differs from the engine's value while the layer is already in Extern mode. Switching Extern on, a rebuilt engine and a project load store the values without sending.
- **Why:** A project load or a host reset must not reprogram external gear. Send On Load stays the explicit way to send on a program load.
- **Alternatives:** Send every value on enable (surprises on project load). Send only from the editor dials (host automation would do nothing).
- **Impact:** `crates/nord-plugin/src/midi_menu_params/extern_layer.rs`; no sound change.
