### D2023. The Farfisa stage lowers the key weight as the ARM does

- **Status:** proposed 2026-12-29
- **Decided by:** the owner at merge.
- **Context:** The opt-in Farfisa processor held every key at `1/48`. The ARM writes a smaller weight with each held key ([organ-farfisa-key-count](../research/organ-farfisa-key-count.md)).
- **Decision:** Port the law into the stage with no extra switch.
- **Why:** The stage is already opt-in and the law is exact on the ARM for 1 to 63 keys, pressed and released, per layer; above that it is ASSUMED.
- **Alternatives:** A second switch (it would keep a known wrong path selectable for no use).
- **Impact:** Chords with `--farfisa-processor on` are quieter (4 and 8 keys: 1.5 dB). One key renders the same. No default render changes.
