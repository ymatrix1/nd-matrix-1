### D1278. The Vox key timeline stays the mean-phase case

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** 3 / 17 / 47 ticks could have been lower bounds if the ARM needed longer than the timer count. It needs about 3,000 instructions to the first message ([arm-vox-key-timing](../research/arm-vox-key-timing.md)); the counts are one arrival phase of a 4 tick parser poll and a free-running 30 tick drain.
- **Decision:** keep the engine timeline and its default; correct the wording.
- **Why:** the engine key-down gaps (14 and 30 ticks) equal the mean over all arrival phases. The key-up values 1 / 7 / 37 are another phase sample, not the mean (first gap 6 ticks against 14).
- **Alternatives:** model a free-running drain per press (no audible evidence; future work). `--vox-key-queue on` changes the queue order only.
- **Impact:** no render change.
