### D1382. Pattern step numbering follows the ARM under the step law

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** D1297 left step numbering with a Pattern unmeasured. The ARM run ([arp-step-law](../research/arp-step-law.md) section 6) shows the counter moves once per triggering pattern position, keys held or not, and KB Sync restarts the pattern at its first step.
- **Decision:** under `--synth-arp-step-law`, a released KB Sync off arpeggio keeps running its Pattern and counts only triggering positions, and KB Sync no longer reads one pattern step ahead. No new switch.
- **Why:** both are properties of the same step counter D1297 ports, and the switch is off by default.
- **Alternatives:** a separate switch (two switches for one counter); fix the KB Sync start in the default too (it changes default renders, which needs the flip decision).
- **Impact:** default renders unchanged. Under the switch, up to 9 factory programs can sound different. The default still starts a KB Sync pattern at its second step.
