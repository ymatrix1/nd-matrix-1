### D1775. The firmware program reverb runs in `f32` by default

- **Status:** proposed. Merging the pull request that adds this file accepts it.
- **Decided by:** owner, 2026-12-26, as relayed by the orchestrator session; the author of this entry did not receive it from the owner directly. Relayed words: "Ligar reverb leve", answering "Ligo a versão mais leve do reverb por padrão, com opção de voltar à exata?".
- **Context:** the 40-bit format of the firmware reverb is a large part of the block cost (TD-14, [program-block-cost](../research/program-block-cost.md) s5).
- **Decision:** `FirmwareFx::reverb_f32` is on by default. `--legacy-reverb-f32` restores the 40-bit path; `--legacy-fx-ports` and `--legacy-all` imply it.
- **Why:** median block time over the factory programs falls by 9 %, programs with p99 over 2.6 ms fall from 19 to 3; the difference stays under -94 dBFS and 0.12 dB of level. No score of the 17 synth clips moves and no factory program clips, clamps or goes silent because of it ([reverb-f32-default](../research/reverb-f32-default.md)).
- **Alternatives:** keep the 40-bit default (cost). Drop the 40-bit path (it is the only one checked against the DSP).
- **Impact:** the default is no longer word for word with the DSP. `--legacy-reverb-f32` is, and keeps the golden tests. New file `fx/reverb_format.rs`; each chain reserves both formats (about 1.2 MB more) so that a change on the audio thread allocates nothing; `ns4 bench` output hashes change, and so does `render_hash` (segments `engine` and `fx`).
