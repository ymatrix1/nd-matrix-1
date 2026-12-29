### D1987. The SHAPE saw stage stays opt-in

- **Status:** proposed
- **Decided by:** agent, from the task of bean `ns4-fg17`; the merge decides.
- **Context:** D1291 left the default of `--synth-fw-shape` open. It was now compared with the LLE on the 20 factory programs that sound `SHAPE` saw ([synth-osc-stand-ins](../research/synth-osc-stand-ins.md)).
- **Decision:** Keep it opt-in.
- **Why:** 5 programs move; `Leaky Stabs II`, part of the D22 guard set, goes 6 dB away in level and from 3.0 to 8.1 dB in colour (`EMPIRICAL`).
- **Alternatives:** Flip for the two programs that gain (rejected: a guard program gets clearly worse).
- **Impact:** No code change. Bean `ns4-sawl` traces the cause.
