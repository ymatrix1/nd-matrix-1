### D1914. The project names banks from merged banks and dropped files

- **Status:** proposed 2026-12-27 (headless tests only; not verified in a DAW).
- **Decided by:** Claude Code session on issues #1222 and #1779, for review by the repo owner.
- **Context:** D1115 stores hand-picked banks by entry name. A dropped file was looked up inside the library and came back silent, and merged banks were not named.
- **Decision:** A stored bank is an entry of the library, a merged bank's path plus entry, or a file's absolute path. On reopen, a sound the library lacks is also looked for in the merged banks of the user's `modern_ui.json`. No audio is stored.
- **Why:** The project then plays what was saved, and the merged list is the one the editor already resolves against.
- **Alternatives:** Copy the sample into the project (size, and D20); store the merged list in the project (goes stale when the user moves banks).
- **Impact:** Projects may hold paths of merged banks and dropped files. An older version reports such a bank as not found. Without any library file, no bank is loaded on reopen.
