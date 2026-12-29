### D1984. The stored synth layer pan is heard by default

- **Status:** proposed
- **Decided by:** agent, from the task of bean `ns4-fg05`, under the standing approval of flips validated against the firmware quoted in [orchestration-notes](../research/orchestration-notes-2026-12.md); the merge decides.
- **Context:** `--synth-layer-pan` was opt-in ([synth-layer-pan](../research/synth-layer-pan.md)); factory programs store a pan that was silent.
- **Decision:** `SynthLayer::layer_pan_law` is on by default; `--legacy-synth-layer-pan` (also `--legacy-all`) turns it off. `--synth-drive-filter-off`, listed in the same bean, stays opt-in ([D1595](D1595-five-synth-switches-default.md)).
- **Why:** The law equals the ARM gain words (`VERIFIED`), and against the LLE the width gap of the panned programs falls from a median 6.1 to 1.8 dB with effects off.
- **Alternatives:** Keep opt-in (rejected: programs panned wide play mono). Flip Drive with the filter off too (rejected: ASSUMED chip path, and the LLE census moves away).
- **Impact:** Programs with a synth layer pan. Placement ahead of the layer effects stays `ASSUMED`. `render_hash` output byte-identical to `main`; no D22 guard segment uses a panned program, and the 17 clips were not rerun. `program_sweep` of the 384 factory programs, default and firmware modes, against `main` at `0338d1bc`: 32 renders change, 3 by more than 0.5 dB RMS (at most 0.78), no new NaN, silent or clipping render. Width gaps that grow are all on `Sample` layers, whose levels against each other already differ from the LLE ([synth-layer-pan](../research/synth-layer-pan.md) s4.1, bean `ns4-slvl`).
