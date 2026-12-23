### D1394. The Pipe velocity term and the B3 boot Swell word are opt-ins

- **Status:** accepted
- **Decided by:** Claude, per D22, on the task of the B3 and Pipe level gap under `--organ-level chain`; no default change.
- **Context:** native `chain` read 5.3 to 7.6 dB under the LLE for Pipe and B3 ([piano-organ-lle-balance](../research/piano-organ-lle-balance.md)).
- **Decision:** `--firmware-pipe-velocity` scales the Pipe weights by `256 / 127`; `--firmware-b3-chain-swell` divides B3 under `chain` by `b3_swell_gain(swell_word(100))`. Both off by default; B3 Bass excluded.
- **Why:** [organ-pipe-b3-chain](../research/organ-pipe-b3-chain.md). Both operands are read from a run: the posted bank words, and `DM 0xB44CD` in the captured B3 state and in the LLE.
- **Alternatives:** make them part of `--organ-level chain` (rejected: changes an existing opt-in); apply the Pipe term to the default law (rejected: `K` was fitted on the clips without it); recapture the B3 tables at pedal 127 (rejected: needs the capture harness, same result).
- **Impact:** default render unchanged. 7 factory programs with a Pipe organ section; 24 B3 ones under `chain`.
