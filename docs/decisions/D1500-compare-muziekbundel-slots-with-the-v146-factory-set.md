### D1500. Muziekbundel clips of changed slots use the RevJ v1.46 factory set

- **Status:** proposed
- **Context:** OQ56 asked whether the programs on the hardware of the Muziekbundel video match the v1.66 factory restore. The RevJ v1.46 restore carries all 77 program names of the video, v1.66 carries 74 ([bank-v146-video](../research/bank-v146-video.md) s1).
- **Decision:** Comparisons of A:41, A:43, A:45, A:61, B:16 and B:21 of that video render from the RevJ v1.46 file, kept local. The other slots keep v1.66. The Part A video matches neither file, so a difference there is not read as an engine gap before the program is known to be the same. OQ56 is closed.
- **Why:** Those six slots differ in sound or content between the files. The other 71 decode to the same fields, and every sound they resolve is the same data (same-name sample files differ only in the header location, [bank-v146-video](../research/bank-v146-video.md) s2).
- **Alternatives:** Move every comparison to v1.46 (rejected: the engine and LLE are v1.66 and the other programs are the same). Keep v1.66 (rejected: A:41 and A:45 are not in it).
- **Impact:** Docs only. No code, constant or default changes. No vendor file is committed.
