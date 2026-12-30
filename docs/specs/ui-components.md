# UI components

Every screen, overlay, dialog and the plugin editor is to be built from `crates/nord-gui/src/modern_ui/components`, which reads colours, sizes, radii and type from `modern_ui/theme`. A style preset is then data only: a set of token values.

## 1. The rule and its check

`python tools/check_ui_components.py` (CI) counts, per file, raw `egui` controls, windows and frames (`widget`), literal colours (`colour`) and literal sizes (`size`) outside `components/` and `theme/`. `tools/ui-components-baseline.txt` lists what remains and may only shrink. A file that improves must lower its line (`--write`). The only exceptions are the paths in the script's `EXEMPT`, each with its reason. The work ends when the baseline is empty.

It counts text patterns: it does not see a literal passed through a local `const`, or a helper that wraps a raw widget outside `components/`. Review covers those.

## 2. What exists (`components/`)

`Chip`, `PrimaryButton`, `Select`, `Knob`, `Fader`, `Drawbar`, `LayerButton`, `LayerPower`, `PowerButton`, `LedDot`, `MorphPill`, `Scope`, `SoundField`, `ZoneButtons`, `PedalFlags`, `OctaveStepper`, icon buttons (`Close`, `Gear`, `Theme`, `Undo`, `Star`, `Step`), `Panel`, `SectionCard`, `SpacedRow`, badges.

## 3. Gap list (2026-12-28, `main`)

49 files: 131 `widget`, 47 `colour`, 390 `size` (counted by `tools/check_ui_components.py`).

| Area | Files | widget | colour | size |
|---|---|---|---|---|
| Dialogs (browser, save, setup, Memory Protect) | 4 | 40 | 0 | 99 |
| Settings | 3 | 24 | 2 | 68 |
| Top bar, banner, ribbon | 6 | 20 | 3 | 63 |
| Footer and keybed | 3 | 5 | 32 | 56 |
| Other `modern_ui` (organ bay, shared parts, the rest) | 13 | 19 | 3 | 31 |
| Effects bay | 2 | 2 | 3 | 22 |
| Piano bay | 1 | 1 | 0 | 19 |
| Synth bay | 8 | 2 | 0 | 19 |
| Outside `modern_ui` (update, OS file, pickers, plugin editor) | 9 | 18 | 4 | 13 |

A raw `egui` slider fails outright, with or without a baseline line (`TrackSlider` is the slider).

The check counts by spelling. `set_width`, `desired_width`, `Vec2::splat`, widgets imported by name and files named like tests are not counted. With `--base`, a new file may take counts (a split or rename) while no category total rises.

Components still missing:

| Component | Replaces |
|---|---|
| Text styles and spacing tokens | the literal `.size(..)`, `add_space(..)`, margins and radii (most of `size`) |
| `Button` (plain, one height) | `egui::Button`, `ui.button`, `small_button` |
| `Segmented` | hand-made segmented switches (layout, wheels / XY, bend range, browser scopes) |
| `Field` (text, number) | `egui::TextEdit`, `egui::DragValue` |
| `Toggle`, `Slider` | `ui.checkbox`, `egui::Slider`, the hand-made UI scale slider |
| `Dialog` (title, X at the top right, body) | the `egui::Window` / `Modal` of each dialog |
| `Menu` (context and overflow) | `menu_button`, `context_menu` bodies |
| `ColourSwatch` | `color_edit_button` |
| `Keybed`, `Wheel`, `XyPad`, `ZoneRail`, `Meter`, `Toast` | painted by hand with literal colours in the screens |

## 4. Plan

One pull request per area, each lowering the baseline and reporting the new count, with no visual change in the default theme (before and after pictures compared). A fix of a reported problem is shown before and after.

| Step | Content |
|---|---|
| 1 | This list and the check |
| 2 | Tokens for text and spacing; `Button`, `Segmented`, `Field` |
| 3 | `Dialog`, `Menu`; the four dialogs |
| 4 | Settings (`Toggle`, `Slider`, `ColourSwatch`) |
| 5 | Top bar, banner, ribbon |
| 6 | Footer and keybed (`Keybed`, `Wheel`, `XyPad`, `ZoneRail`) |
| 7 | The bays |
| 8 | Outside `modern_ui` and the plugin editor; empty baseline |

The UI stack (#1833, #1906, #1916, #1926) is merged, so steps 2 onward can start. The count only goes down from here.

`nord-manager` (the separate library manager app) is not counted.

## 5. Adding a component

1. One module in `components/`, typed props, `show(ui) -> Shown`, no writes to panel state.
2. Colours, sizes, radii and type from `theme` accessors and `theme/tokens.rs`; a new token carries its provenance tag.
3. An accessibility name (`name_button`, `name_slider`) and a `tag` when it has an inventory id.
4. A state in the gallery and its text snapshot (`UPDATE_SNAPSHOTS=1`).

## 6. Adding a style preset

Presets arrive with the style work (#1916, #1926): a preset is a `Skin` value of tokens, or a saved `UserStyle`. A component that reads only tokens needs no change for a new preset.
