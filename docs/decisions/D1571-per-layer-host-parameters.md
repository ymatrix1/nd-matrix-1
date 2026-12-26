### D1571. Per-layer host parameters: what gets one, and how old projects treat them

- **Status:** accepted 2026-12-25
- **Decided by:** the session of `ns4-4w9l` / `ns4-h7he`, under the owner's instruction to decide without asking
- **Context:** The editor dropped Synth Octave, Osc Env Attack and Decay, Detune, Filter Model, KB ZONE and the Aux KB LEDs, and the beans also listed the piano model dial. All 32 program-hold group bits are taken.
- **Decision:** (1) Add `syntht_*_{1,2,3}` and `zone_kb_{1..7}`. (2) Aux KB LEDs write the existing `auxkb_*` masks, no new ids. (3) The new ids join the `SynthLayers` and `Layers` hold groups, and `program_hold::added_later` keeps them out when a project without moved names arms a whole group. (4) No host parameter for the piano model dial.
- **Why:** A second Aux KB parameter would let two ids fight over one engine flag. Arming the new ids from an old project would write their defaults over the loaded program. A dial position indexes the models of the user's own library, so automation would pick a different piano on another machine, a pick loads samples off the audio thread, and the pick is already saved with the project (`loaded_presets.rs`).
- **Alternatives:** New hold groups (needs a wider `hold_armed`, which an older build could not read); one bool per Aux KB layer (two sources of truth); a model index parameter (not stable across libraries).
- **Impact:** [daw-plugin](../specs/daw-plugin.md), [control-inventory](../specs/control-inventory.md), `param-ids.snapshot`, beans `ns4-4w9l` and `ns4-h7he` closed. Extern on/off still has no host parameter.
