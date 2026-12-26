### D1655. A Gate pattern takes position 0 at the first grid point

- **Status:** proposed
- **Decided by:** agent (the owner decides by merging the pull request)
- **Context:** the LLE plays pattern position `p` at grid point `p`, position 0 at time 0. The engine took position 0 at the first boundary, one step later ([sequencer-first-position](../research/sequencer-first-position.md), bean `ns4-p3gt`).
- **Decision:** by default a Gate pattern takes position 0 at time 0. `--legacy-gate-pattern-start` and `--legacy-all` restore the old start. The opt-in arpeggiator step law does the same without a switch of its own.
- **Why:** firmware run in the LLE; A:17 rhythm correlation goes from 0.41 to 0.67 under default options.
- **Alternatives:** an opt-in (leaves a confirmed offset in the default); a float test on the counter (read position 0 twice after a KB Sync reset).
- **Impact:** renders change only for a layer in Gate mode with a Pattern (one factory program, A:17). Power-on against program load is not determined.
