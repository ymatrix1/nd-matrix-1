### D1876. A single CBIN file opens by its header tag, and a `.ns4t` is reported, not applied
- **Status:** accepted
- **Decided by:** the implementing agent (bean `ns4-loos`; the owner asked it to decide without asking)
- **Context:**
  The app had to open single `.ns4y`, `.ns4o`, `.ns4n`, `.ns4l` and `.ns4t` files. No field of the `.ns4t` payload is decoded (bean `ns4-fg13`). A `.ns4l` header names a Live slot, and the bean asks for it to load like a program.
- **Decision:**
  - Dropped and picked files share one path. The CBIN header tag decides what a file is, not its extension.
  - A preset loads into its whole section. A `.ns4l` becomes the running program and no Live slot is written.
  - A `.ns4t` is validated, changes nothing, and the app says that all its system, pedal and MIDI settings are ignored.
  - Loose programs resolve pianos and samples from the open banks, like a backup entry.
- **Why:**
  The bean allows "says which it ignores". Guessing a layout would write wrong global settings. Writing a Live slot would replace stored work the user did not ask to replace.
- **Alternatives:**
  - Read the `.ns4t` payload with the FX layout, as `tools/ns4_inspect.py` does: known to be wrong.
  - Put a `.ns4l` into the slot its header names (`import_live_file`): not what the bean asks.
  - Load a preset into the focused layer only: the file holds a whole section.
- **Impact:**
  `ns4-fg13` still owns the settings layout; when it lands, `Opened::SettingsIgnored` becomes a load. Spec: `docs/specs/cbin-and-presets.md` section 2.4.
