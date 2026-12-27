### D1793. The plugin window follows a UI scale below 100 %

- **Status:** proposed 2026-12-27
- **Decided by:** not yet (owner review of the pull request)
- **Context:** Issue #1779: the plugin editor did not fit a 14 inch screen at 85 %. `A-` rescaled the contents inside the same window.
- **Decision:** Below 100 % the editor asks the host for a window scaled with the UI, at least 720 x 520. From 100 % up the window keeps its size, and growing back never goes past the size it had before shrinking.
- **Why:** The window then fits, with the same content in it. The screen size is not known to the plugin on macOS or Linux, so growing the window above 100 % could put controls off the screen.
- **Alternatives:** Keep the window and let `A-` only fit more content (does not help a window larger than the screen). Shrink to the monitor work area on open (done on Windows only; needs platform code elsewhere). Allow scales under 85 % (text gets hard to read).
- **Impact:** `crates/nord-plugin/src/editor/window_scale.rs`, one accessor in the vendored `nih_plug_egui`, `docs/plugin-editor.md`. At 85 % with a window that already fitted, the window now gets smaller instead of showing more of the panel; the corner handle enlarges it again. Not checked in a DAW host.
