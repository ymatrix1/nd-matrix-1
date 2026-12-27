# Modern layout proposal (v2)

Status: **rejected** (2026-12-27, [D1814](../decisions/D1814-modern-layout.md)): the owner wants the current Modern UI improved, not replaced. Kept as a record. Mockup: [layout-v2.html](../mockups/layout-v2.html) (`?v=overview`, `organ`, `effects`). It is a static drawing of our own UI; nothing in it runs.

Goal (owner, 2026-12-27): every control of the instrument, in a better and modern layout, not a copy of the hardware panel.

## 1. Screens at 1512 x 945 (14 inch), scale 2

| Perform | Organ | Effects |
|---|---|---|
| ![Perform](../img/gui/layout-v2-overview.png) | ![Organ](../img/gui/layout-v2-organ.png) | ![Effects](../img/gui/layout-v2-effects.png) |

In the mockup no card is clipped at this size. That is a property of the drawing, not yet of the app.

## 2. Hierarchy

| Always visible | Content |
|---|---|
| Top bar | program, Store, Undo, Layer Scene, Split, Transpose, Clock, Morph sources, Shift latch, Menus, Panic |
| Tabs 1 to 7 | Perform, Organ, Piano, Synth, Effects, Program / Split / Morph, Extern (number keys) |
| Mixer rail | 7 layer faders with their on/off dots, and Master |
| Footer | pitch stick, wheel, pedals, keybed (collapsible, as today) |

| Tab | Holds |
|---|---|
| Perform | the few controls of each section that are played live |
| Organ, Piano, Synth, Effects | every control of that section, one section at a time at full size |
| Program, Split, Morph | split points and crossfades, morph assignments, transpose, clock, program list, Preset Library, Live |
| Extern | the Extern page and its menu settings |
| Menus (drawer) | System, Sound, Organize, Aux KB, Output, Pedal, MIDI |

## 3. Shift functions, menus and LEDs

| Hardware | Here |
|---|---|
| Shift function printed under a control | its own visible control, marked with a small Shift arrow. Holding the keyboard Shift key or latching the top bar Shift highlights them all |
| Press and hold | a normal control or a list next to the button; no hidden long press |
| LEDs and ladders | the state of the widget itself (lit chip, fader fill, ladder beside a fader) |
| OLED pages | the Synth tab shows every page's parameters at once, grouped Oscillator, Filter, Envelopes, LFO, Arp |

## 4. Input

| Input | Rule |
|---|---|
| Knob size | at least 46 points, name and value always shown |
| Mouse | drag up or down; Shift drag for fine steps; double click resets |
| Trackpad and wheel | two finger scroll over a knob or fader turns it |
| Keyboard | Tab moves focus, arrows step by one firmware step, Page Up / Down by ten, number keys pick a tab |
| Right click | reserved for MIDI learn (another change in progress) |

## 5. Smaller and larger windows

The text scale pills stay. Below 1280 points of width the mixer rail narrows to dots and faders only. Above 1800 points the Perform tab shows two detail tabs side by side.

## 6. Order of implementation, once approved

1. Shell: tabs, rail, Shift latch, knob input rules. No control changes.
2. One change per tab: Effects, Organ, Piano, Synth, Program / Split / Morph, Extern, Menus.

Each change updates `crates/nord-gui/data/modern_controls.tsv` (the coverage ratchet) and adds 2x screenshots.

## 7. Open questions for the owner

| Question | Proposed default |
|---|---|
| Is one section per tab acceptable, with Perform as the home screen? | yes |
| Keep the current 2x2 view as an option for large screens? | no, one layout to maintain |
