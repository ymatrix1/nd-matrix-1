### D1832. Control Pedal Type acts on CC11; Swell Pedal Type does not

- **Status:** proposed (decided when the pull request is merged)
- **Decided by:** repo owner (task: close the pedal type audit gap), applied by the agent
- **Context:** the Pedal menu showed Control and Swell Pedal Type without effect. The firmware has one linear conversion for both jacks; only the Nord SP-2 sub-type has its own curve ([panel-analog-inputs](../research/panel-analog-inputs.md) s8).
- **Decision:** `ControlPedalType` (default Nord EP) conditions `CC11`; Nord SP-2 applies the firmware curve. Swell Pedal Type stays UI only.
- **Why:** every other choice differs only in jack wiring, which a `CC` does not carry. The default is the identity, so no default output changes.
- **Alternatives:** leave both UI only (rejected: SP-2 differs); store the Swell type in the engine (rejected: it would do nothing).
- **Impact:** new host parameter `pedx_ctrl_type`. A user who had saved Nord SP-2 now gets its heel dead zone. `ASSUMED`: `CC11` is the travel the jack would read.
