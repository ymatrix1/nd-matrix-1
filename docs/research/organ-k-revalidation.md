# Organ level `K` revalidation on current main (not measured)

- **Checked:** 2026-12-16
- **Sources:** [D113](../DECISIONS.md), [organ-k-controls](organ-k-controls.md), [audio-remaining](audio-remaining.md) rows 3 and 9, D292, D304, D306, #887, #889.
- **Question:** does the single `K = 2.8` still hold per organ engine (B3, Vox, Pipe, Farfisa, Bass) against LLE `pno1`/`org` (firmware is the only oracle), and does FIR0 (D304/D306) or the live chain explain it?

## Result: negative, no measurement was taken

The session had about 12 minutes before its hard deadline (22:40 local, 2026-12-16) and the worktree has no `.reference/` (factory bank, OS image) and no `target/`. The LLE runs behind `tools/compare_core_lle.py` need the 3 GB bank, the unpacked firmware and a release build of `nord-core` plus `nord-tools`; that build alone exceeds the window. Nothing below is new evidence.

| Engine | D113 state (2026-11-15, replay clips) | Current-main re-measure | Status |
|---|---|---|---|
| B3 | `K` needed 3.5 (video notes, vel 100); 4.9 to 8.4 (Transkun) | not run | open (#887/#889 changed the chain) |
| Vox | 2.3 (video); 1.7 to 1.8 (Transkun) | not run | open (D292 changed the chain) |
| Pipe | 2.7 (video); 3.6 to 6.2 (Transkun) | not run | open |
| Farfisa | no clip | not run | open |
| Bass | no clip | not run | open |

## What can be said from existing evidence

- D113 concluded the spread is the replay stimulus, not the engine (3.7 dB spread on video notes, all within 2 dB of 2.8), resting on in-band linearity (slope 0.97 to 1.00). FIR0 (D304) is a Leslie cabinet IR after the organ level stage and D306 adds its tail only opt-in, so neither touches the pre-Leslie level that `K` scales. No newly found firmware word is a candidate to explain `K`. This is inference, not a measurement.
- No per-engine `K` option was added: without a measured gap there is nothing to tune, and D113 rejected a per-engine table as fitting the replay choice.

## Implications

`K = 2.8` is unrefuted but unrevalidated on the post-D292/#889 chain.

## Follow-ups (rescoped by the owner: firmware is the only oracle, no hardware clips)

1. The main checkout has `.reference/`; a session with time should run `tools/compare_core_lle.py` per organ engine (B3, Vox, Pipe, Farfisa, Bass) on the 26 `pno1` organ programs, default and `B3Wheels`, and fill the table.
2. Search the ORG core 2 / lane mixer / send-gain code for the words that set each engine's level (gains, lane mixer, send gains, `K`). If a word is found, implement it opt-in with a test; if not, record a negative result.
3. Default unchanged; the B3Wheels flip D225 stays with b3-presence-d225.
