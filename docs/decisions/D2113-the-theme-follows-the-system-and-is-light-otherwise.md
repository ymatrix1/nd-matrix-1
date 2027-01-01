### D2113. The theme follows the system and is light otherwise

- **Status:** accepted.
- **Decided by:** project owner.
- **Context:** The app started dark whatever the desktop used. The AppImage catalog test suggested following the system.
- **Decision:** Follow the system by default: dark only when it asks for dark. A stored choice wins. Without a stated preference, light.
- **Why:** It matches the desktop; a user's earlier setting is kept.
- **Alternatives:** Keep dark as the default (rejected by the owner); ask only `winit` (reports nothing on X11 or in plugin windows).
- **Impact:** A new install is light unless the system asks for dark. The app runs one short system query at start. Existing installs keep their saved theme.
