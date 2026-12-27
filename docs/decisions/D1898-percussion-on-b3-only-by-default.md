### D1898. Percussion on B3 only is the default

- **Status:** accepted
- **Decided by:** repo owner: "you can go ahead and flip whatever is validated against firmware" (translated from Portuguese), relayed in the task of the session that opened the pull request; applied by the agent.
- **Context:** [D1503](D1503-percussion-on-b3-only-is-an-opt-in.md) added `--percussion-b3-only` as an opt-in and left the flip to a flips session. On the booted ARM harness a percussion edit changes the key writes of the B3 model only, and the full LLE renders the one factory program with percussion on another model (`Tiny Transistor`, Farfisa) the same with it off ([organ-percussion-path](../research/organ-percussion-path.md) section 3).
- **Decision:** the engine and `FirmwareOptions` add the percussion partial on a B3 layer only, B3 Bass excluded. `--percussion-b3-only off` and `--legacy-all` restore the partial on every model that sums drawbars.
- **Why:** it is the measured firmware behaviour, agrees with the manual (p.20) and adds no `ASSUMED` part.
- **Alternatives:** keep it opt-in (rejected: it is validated and nothing blocks it); remove the old path (rejected: every flip keeps an opt-out).
- **Impact:** supersedes the default in D1503. Over the 384 factory programs one render changes (`Tiny Transistor`). The golden render hash is unchanged. D22 guard, run on `df621d15` with #1898 and #1920 merged locally: 17 synth clips unchanged (mean 3.435); 26 demo segments 2.732 to 2.727 (`fx_amp`, this program, 4.09 to 3.95), none worse.
