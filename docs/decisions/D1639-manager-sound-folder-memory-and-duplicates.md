### D1639. ND Manager: sound folder, memory by file size, duplicates only reported

- **Status:** proposed 2026-12-26
- **Decided by:** open; the implementing agent's choice, for the owner to review with the pull request.
- **Context:** bean `ns4-3l0e` asks for a sound folder, piano and sample memory meters and a duplicate finder. The instrument's own memory accounting and the fork's pack banks `I..Z` are not known.
- **Decision:** the folder is a last-resort source for a save (after the base and every open library), its bytes copied unchanged. Memory is the sum of file sizes against 2 x 2^30 (piano) and 2^30 (sample) bytes, ASSUMED; going over is shown, not refused. Duplicates are reported, never removed. Pack banks are not modelled; the banks stay `A..H`.
- **Why:** the v1.66 factory set holds 2,107,223,472 piano and 1,035,508,992 sample bytes, over 2e9 and 1e9, so decimal units would reject it. A wrong automatic removal would lose a user's sound.
- **Alternatives:** decimal gigabytes (rejected above); refusing an over-capacity save (the capacity is ASSUMED); removing duplicates (programs find sounds by name, and presets may use them); only listing the folder without using it in a save.
- **Impact:** a save can now add sounds from a folder the user opened; without one, behaviour is unchanged. Spec: [library-manager](../specs/library-manager.md) s7. Open: OQ101.
