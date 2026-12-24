### D1450. The SHARC interpreter decode cache has 32768 slots

- **Status:** accepted.
- **Decided by:** the task of the LLE speed work (bean `ns4-dcch`), Claude Code session.
- **Context:** the direct-mapped decode cache had 4096 slots and the DSP images run loops further apart than that.
- **Decision:** 32768 slots per core.
- **Why:** EMPIRICAL: median DSP time 11.30 s to 8.59 s with the same digest; 65536 and 131072 are within the spread of the runs ([sharc-core](../specs/sharc-core.md) section 13).
- **Alternatives:** 8192 or 16384 (slower); 65536 (twice the memory, no measured gain); a set-associative cache (more work on the hit path, not measured).
- **Impact:** 2.9 MB per core instead of 360 KB. Output unchanged.
