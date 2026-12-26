### D1522. The synth and organ delay loop latency is its own opt-in switch

- **Status:** accepted
- **Decided by:** agent (task set by the orchestrator session: off until checked against the LLE)
- **Context:** [D1401](D1401-the-delay-loop-latency-is-an-opt-in-switch.md) left the synth and organ units unchecked. A `sharc-fx` probe shows both send the previous block's taps ([fx-delay-loop-units](../research/fx-delay-loop-units.md)).
- **Decision:** `--fx-delay-loop-latency-units` delays their feedback by two frames of the unit's own rate, off by default. `--fx-delay-loop-latency` stays piano only.
- **Why:** A separate switch keeps what the piano switch renders today, and the two can be scored apart.
- **Alternatives:** Widen the piano switch: changes its renders, and its null covers the piano unit only.
- **Impact:** Only renders with the switch differ.
