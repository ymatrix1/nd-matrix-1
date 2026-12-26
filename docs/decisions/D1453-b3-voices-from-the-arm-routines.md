### D1453. B3 key voices come from the ARM's routines, opt-in

- **Status:** accepted
- **Decided by:** agent (WP6 b), within the owner's "port and check, flips later" rule
- **Context:** The B3 stage replayed captured voice records and window words. OQ18 left a per press voice slot jitter undecoded. It is a partial order table indexed by the item call counter, plus contact delays ([organ-b3-voice-alloc](../research/organ-b3-voice-alloc.md)).
- **Decision:** Port the ARM's B3 key-down and key-up behind `--b3-voice-alloc on` (off by default, needs `--b3-processor on`). Tables are read from the user's OS file. The voice pool is shared with the Bass allocator.
- **Why:** The writes and voice records equal the ARM's. The captured records hold one press order only.
- **Alternatives:** More captured records (does not cover the call counter or held keys); make it the default (the stage audio with these words is not checked against the oracle).
- **Impact:** New switch, new files under `organ/`. Default audio unchanged. An OS file whose tables are not found keeps the record path.
