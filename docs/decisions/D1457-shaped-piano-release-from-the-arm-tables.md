### D1457. The shaped piano release from the ARM tables is opt-in

- **Status:** accepted; superseded in part by [D2162](D2162-the-shaped-piano-release-is-the-default.md) (the switch is on by default).
- **Decided by:** agent (opt-in only, D22)
- **Context:** shaped-release sounds played the engine's 80 ms fall; the ARM words were not traced ([piano-shaped-release](../research/piano-shaped-release.md)).
- **Decision:** add `--firmware-piano-shaped-release`, in no bundle. A released voice of a shaped sound runs the SMP recursion with the table entries of its per-key code. The tables are read at setup from the user's OS update file.
- **Why:** the words equal the table entries in 9 of 9 ARM runs, and the tables must not be committed (D128).
- **Alternatives:** fit a curve to the words (a compressed copy of the tables); make it the default (needs the owner's approval, no hardware check).
- **Impact:** default renders are unchanged. With the switch on, shaped sounds fall much faster after the key release (73 factory layers in 69 programs).
