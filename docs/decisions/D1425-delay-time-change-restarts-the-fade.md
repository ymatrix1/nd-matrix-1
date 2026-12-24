### D1425. A delay time change during a cross-fade restarts it

- **Status:** superseded by [D1431](D1431-delay-time-writes-are-250-ms-apart.md)
- **Decided by:** agent (WP4, flip blocker named by the orchestrator session)
- **Context:** `--fx-delay-time-fade` ([D1342](D1342-organ-delay-time-change-cross-fades-opt-in.md)) held a second time change until the fade ended, tagged ASSUMED. The ARM writes `lenB = old`, `step = 0`, `lenA = new`, `step = 15` with 30,646 instructions between the two `step` writes, so the PRU resets the weight ([fx-delay-pru](../research/fx-delay-pru.md) s5).
- **Decision:** Every change of the target restarts the fade from the previous target.
- **Why:** It is what the firmware does on the piano and synth units; the organ words are the same handshake.
- **Alternatives:** Keep waiting (smoother, not firmware). Restart from the current blend (no firmware path does it).
- **Impact:** Only renders with the switch and a second change within 50 ms differ. A time that moves on every frame is read at its previous target, as without the switch.
