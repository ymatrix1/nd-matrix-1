# Commands

Keys, clicks and drags of `nd-matrix-1` (standalone) and the CLAP / VST3 plugin. A short list is
also in Settings (gear), System tab, "Shortcuts & Help".

## Text size

`A-` / `A+` in the top bar shrink or enlarge the whole interface, 85 to 140 % in steps of 8. In the
standalone, `Ctrl -` / `Ctrl +` (or `Ctrl =`) do the same and `Ctrl 0` restores 100 %. The choice is
saved per user (`ns4/config.json`) and read by the standalone and the plugin editor.

## Keys

| Group | Keys | Effect |
|---|---|---|
| Window | `Ctrl + K` | Preset Browser (standalone only) |
| Window | `Ctrl + S` | Save Preset (standalone only) |
| Window | `Ctrl + / Ctrl - / Ctrl 0` | Text size (standalone only) |
| Window | `Esc` | Close the browser, Save dialog, Settings or Setup (Setup only once the OS firmware is loaded) |
| Window | `F12` | Save a screenshot to `screenshot.png` (standalone only) |
| Play | `A S D F G H J K L ; '` | White keys from the base octave (default C4 = MIDI 60) |
| Play | `W E T Y U O P` | Black keys |
| Play | `Z / X` | Base octave down / up |
| Play | `C / V` | Velocity down / up by 8 |
| Play | `Space` | Sustain pedal |

Keys are physical positions, so they are the same on QWERTY and ABNT2. Playing keys are silent
while a text field has the keyboard, while an overlay is open, and after the window loses focus.
In a DAW, `Ctrl` shortcuts belong to the host, and some hosts keep the whole keyboard.

## Mouse

| Action | Effect |
|---|---|
| Click or drag the keybed | Play; lower on the key is louder |
| Drag a knob, fader or drawbar | Change the value |
| Double-click a knob | Reset it |
| Drag the pitch stick / wheels, or the XY pad | Pitch bend, modulation, aftertouch |

## Files

Drop a file on the window: a backup or bundle (`.ns4b`, `.ns4pbundle` and the other library
types), a program (`.ns4p`), a piano (`.npno`, `.sfz`), a sample (`.nsmp4`) or a Nord OS update
(`.exe`, `.dmg`, `.bin`, `.zip`).

## Plugin notes

The plugin window is sized by the host.

## Where it lives

| Part | File |
|---|---|
| `Ctrl` and `Esc` shortcuts | `crates/nord-gui/src/modern_ui/shortcuts.rs` |
| Computer keyboard | `crates/nord-gui/src/panel/computer_keys.rs`, `computer_kb.rs` |
| Dropped files | `crates/nord-gui/src/modern_ui/drop.rs` |
