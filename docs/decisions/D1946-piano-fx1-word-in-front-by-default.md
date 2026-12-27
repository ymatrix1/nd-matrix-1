### D1946. The piano FX1 word is in front of the insert effects by default

- **Status:** accepted
- **Decided by:** repo owner: "Open both draft PRs", answering the agent's question whether to open a draft PR making `--piano-fx1-front` the default; applied by the agent.
- **Context:** [D1621](D1621-piano-fx1-word-in-front-of-the-inserts.md) added the front placement as an opt-in because it is `EMPIRICAL` and differs from the firmware records. The session that asked for this flip reported that the owner approved it after an A/B comparison against a Stage 4 video, with a distance to the hardware of 14.0 against 2.7; this pull request did not re-run that comparison.
- **Decision:** the engine and `FirmwareOptions` apply the piano FX1 bus word on the input of the layer's effect rack. `--legacy-piano-fx1-front` and `--legacy-all` apply it behind the rack as before.
- **Why:** the owner chose it; the LLE comparison of D1621 also reads closer on the programs with an amp or compressor. The D22 guard does not support it: one segment worse, none better ([piano-fx1-front-default-guard](../research/piano-fx1-front-default-guard.md)).
- **Alternatives:** keep it opt-in (rejected by the owner).
- **Impact:** default renders of piano layers with a non linear insert effect change. The placement stays `EMPIRICAL`. The envelope wah gap of D1621 is now in the default: three programs with a wah have a larger third octave colour gap against the LLE than before.
