### D1367. The piano FX1 bus words are an opt-in behind the receiver chain

- **Status:** accepted
- **Decided by:** Claude, per D22, on the task of the piano against organ level; no default change.
- **Context:** the organ enters FX core 1 at unity (D1199), the SMP piano buses through `1.14 x 2.5` (D475). The native core had the organ side (`--organ-level chain`) and the piano receiver chain, without the piano words.
- **Decision:** `--firmware-piano-fx1` turns on `--firmware-piano-chain` and multiplies each piano layer on it that plays an `.npno` sound by 2.85, over the whole layer output (pedal noise included), next to the layer fader. Not the built-in tone, SFZ, or `--piano-smp-ring` (read before FX1). Default off. `K` and the default piano scale stay.
- **Why:** [piano-organ-lle-balance](../research/piano-organ-lle-balance.md). A run of the SMP image reads the word; with it the native piano is +0.42 dB from the LLE (-8.68 dB without), and Vox `chain` is within 0.06 dB. The +0.42 dB holds for three acoustic sounds; PR #1370 reads a sound dependent voice level gap this word does not touch.
- **Alternatives:** make it the default (rejected: B3 and Pipe `chain` still read 5.3 to 7.6 dB under the LLE, no hardware recording); add the words inside `--firmware-piano-chain` (rejected: changes an existing opt-in); a fitted organ scalar for B3 and Pipe (rejected: no firmware word).
- **Impact:** default render unchanged. The flag changes the piano level of the 155 factory programs that sound a piano layer in scene I.
