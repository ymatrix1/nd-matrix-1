### D1739. LLE runs with a scripted hold pedal read the pedal jack first

- **Status:** proposed
- **Decided by:** pending (orchestrator review of PR 1739)
- **Context:** The firmware reads the sustain pedal jack about 0.84 s after boot, and that reading replaces the level MIDI CC 64 set. The LLE has no converter, so it reads "up" and a golden run dropped a held pedal ([lle-pedal-jack](../research/lle-pedal-jack.md)).
- **Decision:** `lle_golden` and `lle_engine_run` run the booted ARM 20,200 ticks before engine tick 0 when the script sets CC 64 or CC 66. Runs without such a pedal are unchanged.
- **Why:** A player cannot press the pedal inside that window, so the harness should not either. Ticks before 0 leave every script's tick numbers as they were.
- **Alternatives:** Settle every run (moves all pins and digests); feed a converter value that mirrors MIDI (invents a jack behaviour nothing shows); send the CC again after the reading (changes the script's messages).
- **Impact:** Renders of runs with `--sustain`, `NS4_LLE_CC=64:..` or `--cc ..:64:..` differ from before: this is a harness bug fix, not a change of an engine default. The live LLE path is unchanged.
