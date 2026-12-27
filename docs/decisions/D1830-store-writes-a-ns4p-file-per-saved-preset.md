### D1830. Store writes a `.ns4p` file per saved preset

- **Status:** accepted 2026-12-27
- **Decided by:** the owner, approving the recommended list of blocked work ("save the whole program").
- **Context:** The Save window of the app kept drawbars, cutoff and resonance only.
- **Decision:** Each preset saved by the standalone keeps a `.ns4p` in `<config>/programs/`, written over the file the program was loaded from. The preferences hold its path. The plugin keeps presets without a file.
- **Why:** `.ns4p` is the instrument's own format, so every unmapped bit is kept and the file opens with the existing tools.
- **Alternatives:** Store more engine fields in the preferences JSON (rejected: a second program format). Rewrite the opened `.ns4b` (rejected: the archive is never modified; Export backup exists).
- **Impact:** [cbin-and-presets](../specs/cbin-and-presets.md) section 5.7, [program-store-recall](../research/program-store-recall.md). Panel settings not yet written: bean `ns4-stop`.
