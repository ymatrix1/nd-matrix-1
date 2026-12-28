# UI style options

- **Checked:** 2026-12-27
- **Sources:** screenshots of `nd-matrix-1 --ui-style <name> --screenshot` under Xvfb at scale 2, 1512x945, no sound library; `tests/ux_geometry.rs`.
- **Question:** which visual styles can the existing layout take, so that the owner can pick one?

## Options

| Style (`--ui-style`) | Colour | Type | Knob | Button | LED | Panel depth |
|---|---|---|---|---|---|---|
| A `current` (default) | blue-black, bright accents | proportional | value arc, shaded body | 5 pt corners | round | top accent bar |
| B `graphite` | neutral greys, muted accents | monospace labels | flat disc, thin arc | nearly square | square | hairline, flat |
| C `aluminium` | light brushed metal, deep accents | proportional | dark cap, scale ticks | 3 pt corners | jewel | bevelled edge, short accent mark |
| D `midnight` | deep navy, vivid accents | proportional | glowing arc | pills | round | drop shadow |
| E `walnut` | warm wood browns, brass lines | proportional | ivory cap, scale ticks | 4 pt corners | jewel | double frame |

Screenshots: [comparison](../img/gui/style-comparison.png), [controls at larger size](../img/gui/style-controls.png), one per style ([A](../img/gui/style-current.png), [B](../img/gui/style-graphite.png), [C](../img/gui/style-aluminium.png), [D](../img/gui/style-midnight.png), [E](../img/gui/style-walnut.png)).

All designs are original. No third-party font, image or logo is added: type uses the two fonts egui bundles, and every knob, LED and frame is drawn in code.

## Tokens

`modern_ui/theme/skin.rs`: a `Skin` holds the palette, knob, LED and card finish, the radius factor, the button padding and the label face. Widgets read the active skin through `theme::` accessors; sizes and the card grid stay shared in `theme/tokens.rs`.

## Checks

- The default is unchanged: the gallery and control snapshots did not change, and screenshots of the main screen (scale 1 and 2), the browser and Settings were pixel-identical to the base branch.
- `every_style_keeps_the_geometry` runs the layout checks on each option.
- `the_options_keep_text_readable` holds body text at 4.5:1 and section names at 3:1.

## Limits

- The studio light mode (sun button) replaces the surfaces and text of the dark styles with the existing light palette; shapes stay those of the style. `aluminium` is light either way.
- Piano keys keep their colours in every style.
- The plugin editor has no `--ui-style` flag; it shows the style chosen in Settings > Appearance.
- Contrast is checked for the built-in styles only; a saved style can be hard to read. Picking a built-in style recovers.

## Implications

The owner picks one style, or parts of several (a `Skin` mixes them freely). Making it the default is a follow-up.

## Follow-ups

- Apply the pick as the default. User presets: Settings > Appearance ([editor](../img/gui/preset-editor.png), [list](../img/gui/preset-page.png), [a saved style](../img/gui/preset-saved.png), [another](../img/gui/preset-daylight.png)).
