### D1920. Pipe wheel steps from the ARM words by default

- **Status:** accepted
- **Decided by:** repo owner: "you can go ahead and flip whatever is validated against firmware" (translated from Portuguese), relayed in the task of the session that opened the pull request; applied by the agent.
- **Context:** [D1463](D1463-pipe-steps-from-the-arm-words.md) added `--pipe-steps` as an opt-in. The increment words and the Fine Tune table are the ARM's (read from the user's OS update file, v1.66 and v1.68), and a step at the firmware frame rate is the bank's `fracmul`.
- **Decision:** with a readable OS update file a Pipe layer steps its bank with those words. `--pipe-steps off`, `--legacy-pipe-steps` and `--legacy-all` keep the 12-TET ladder. Without the file nothing changes.
- **Why:** it is the firmware's own stepping and adds no `ASSUMED` part; the same file-gated rule as the `Pipe2` wave (D1314b).
- **Alternatives:** keep it opt-in (rejected: validated and nothing blocks it); copy the words into the source (rejected: D128).
- **Impact:** supersedes the default in D1463. Over the 384 factory programs 6 renders change. The golden render hash is unchanged, with and without the file. D22 guard on `df621d15`: 17 synth clips unchanged (mean 3.435); 26 demo segments 2.732 to 2.725 (`organ_pipe` 1.27 to 1.08), none worse. Not compared with LLE audio.
