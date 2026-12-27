### D1949. The settled envelope rate tables are opt-in again

- **Status:** accepted
- **Decided by:** repo owner: "Open both draft PRs", answering the agent's question whether to open a draft PR turning the settled rates off by default; applied by the agent.
- **Context:** [D1314a](D1314a-every-verified-switch-is-the-default.md) made the settled rate tables the default although the clip guard moved the wrong way. The session that asked for this change reported that the owner approved it after an A/B comparison against a Stage 4 video (2.6 against 1.6); this pull request did not re-run that comparison.
- **Decision:** `SynthLayer::settled_rates` is off in a new engine and in `FirmwareOptions`. `--synth-settled-rates` and `--firmware-all` turn it on; `--legacy-synth-settled-rates` still parses.
- **Why:** the owner chose it, and the D22 guard reads better on the mean ([settled-rates-off-guard](../research/settled-rates-off-guard.md)).
- **Alternatives:** keep the verified tables as the default (rejected by the owner).
- **Impact:** supersedes that row of D1314a. **The default no longer matches the full-machine amp reading** (`settled_amp_chain_equals_the_full_machine_reading` now tests the opt-in path): the tables in use are the older ones, which that reading shows are off by more than 5 % on most attack indexes. Golden `engine` and `synth` segments are re-recorded.
