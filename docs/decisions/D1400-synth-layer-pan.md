### D1400. The program's synth layer pan exists and is ported behind `--synth-layer-pan`

- **Status:** proposed
- **Context:** [D343](D343-lle-synth-layer-gain-is-the-firmwares-fx1-the-programs-synth.md) recorded that the program record has no synth layer pan. That run edited the JSON `pan` key, which `ns4 convert` does not write into a program. The stored field moves the LLE output by the ARM's pan gain words ([synth-layer-pan](../research/synth-layer-pan.md)).
- **Decision:** reverse point (2) of D343. Read the field as 7-bit two's complement (-60 to 60), apply the ARM law on the layer voice sum under `--synth-layer-pan`, and write it back on program export.
- **Why:** the engine rendered panned programs mono or narrow.
- **Alternatives:** apply it by default (needs the owner's approval); apply it after the layer effects (the firmware placement is not traced).
- **Impact:** default renders unchanged. A decoded layer's default pan is now 0 (centre).
