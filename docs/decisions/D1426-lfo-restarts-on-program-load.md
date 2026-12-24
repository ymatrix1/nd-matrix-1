### D1426. The firmware LFO restarts on a program load

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** the ARM writes a quarter cycle to every layer's LFO phase word on each program change and nothing on a key ([synth-lfo-law](../research/synth-lfo-law.md) section 4). The engine's LFO ran on across loads.
- **Decision:** apply the reset under `--synth-fw-lfo-gen`. No new switch.
- **Why:** it is part of how the firmware generator that switch ports behaves, read from the ARM's own writes.
- **Alternatives:** a separate switch (two switches for one generator); two phases per layer for release tails (which voices keep the old one is not traced).
- **Impact:** default renders unchanged. With the switch on, a slow LFO starts from the same point after every load.
