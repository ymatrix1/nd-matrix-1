### D2111. The AppImage carries GitHub releases update information

- **Status:** accepted.
- **Decided by:** project owner (task of 2026-12-30: the catalog test left two suggestions, "which the owner wants").
- **Context:** The AppImage catalog test passed on v0.1.21 and suggested update information.
- **Decision:** Embed `gh-releases-zsync` information pointing at the latest release and publish the `.zsync` beside the AppImage.
- **Why:** AppImage update tools can then find the next version and fetch only the changed blocks.
- **Alternatives:** No update information (tools cannot update it); a `zsync|<url>` form (needs a stable URL per release).
- **Impact:** Two more release assets; the Linux job installs `zsync`. The app's own updater is unchanged.
