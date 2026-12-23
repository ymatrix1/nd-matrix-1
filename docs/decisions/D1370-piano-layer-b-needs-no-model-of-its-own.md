### D1370. Piano layer B needs no level or audio model of its own

- **Status:** proposed 2026-12-23 (decided when the PR is merged)
- **Decided by:** task from the coordinating session of the repository owner's "implement what can be done" request; the merge decides.
- **Context:** [audio-remaining](../research/audio-remaining.md) rows 4 and 24 left layer B of the two-layer programs open. It writes its own SMP bus (`0x9405A`) and had been measured on one program (D235).
- **Decision:** the engine keeps one voice path for both piano layers. Nothing is ported and no switch is added.
- **Why:** with one sound and one set of settings, the emulated firmware writes the same bytes on the layer B bus as on the layer A bus, and the native layers render the same bytes, in every sounding two-layer factory program ([piano-layer-b-bus](../research/piano-layer-b-bus.md)). The level differences between the two layers of a program come from their sounds and settings.
- **Alternatives:** a layer B gain correction (rejected: the measured difference is zero). Compare only layer B against layer A within each program (rejected as evidence: it mixes two sounds, median +1.31 dB, range -5.05 to +10.11 dB).
- **Impact:** no engine change. Adds `tools/piano_layer_bus.py` and `piano_layer_dry`. The per-sound `LLE - native` gap, seen on both layers, stays with the piano level model. Two layers sounding at once are not covered.
