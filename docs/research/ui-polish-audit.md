# UI polish audit of the Modern UI

- **Checked:** 2026-12-27
- **Sources:** screenshots of `nd-matrix-1 --screenshot` under Xvfb at scale 2 (1280x800, 1512x945, 1728x1080, 1920x1080; layouts Auto, Inline, 2x2, Tabs; light theme; settings and browser), control rectangles from AccessKit (`egui_kittest`), and the public references of section 1.
- **Question:** which alignment, position, spacing, size, clipping and grouping defects does the Modern UI have, and which are fixed without redesigning it?

## 1. References on layout and grouping

Only text descriptions were used. No third-party art, branding or image is copied or committed.

| Reference | What it shows | Used for |
|---|---|---|
| [Apple, Vintage B3 interface](https://help.apple.com/logicpro-instruments/mac/10.1/en.lproj/lgsiba908dd4.html) | Drawbars in the main area; vibrato, drive and percussion together in one control strip under them; rotary speed along the lower edge | Organ: one labelled row per function, drive kept with the effect it drives |
| [Spectrasonics, Keyscape custom controls](https://support.spectrasonics.net/manual/Keyscape/11/en/topic/custom-controls) | The main page groups controls into named categories (Mix, Performance, Timbre, FX) | Keep captions in front of each group, on one column |
| [u-he, Diva](https://u-he.com/products/diva/) | Modules presented in signal order: oscillators, filters, envelopes, effects | Synth bay already follows it; no move |
| [Nord Stage 4 product page](https://www.nordkeyboards.com/products/nord-stage-4) | Separate Organ, Piano, Synth and Effects sections, a fader per layer | The four bays stay; no control changes section |
| [WCAG 2.2, 2.5.8 Target Size (Minimum)](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html) | 24 by 24 CSS pixels, or enough spacing | Hit target list in the UX test |

The B-3X, VB3-II, Arturia B-3 V, Pianoteq and Analog Lab manuals were searched but their layout chapters were not read, so nothing here rests on them.

## 2. Defects

Crops are before and after pairs of this app under `docs/img/gui/`.

| # | Defect (before) | Crop | Result |
|---|---|---|---|
| 1 | Organ: Drive knob hangs under the Rotary row, far from the chips, and stretches the panel | [organ](../img/gui/polish-organ.png) | Fixed: own column beside the Model and Rotary rows, centred on the pair |
| 2 | Organ: Model and Rotary chips start at different x (146.5 and 151.1 pt) | organ | Fixed: one caption column |
| 3 | Organ: captions sit 1.5 pt off the centre of their chips | organ | Fixed |
| 4 | Organ: Vib/Chorus and Percussion chips are right aligned while Model and Rotary are left aligned; in Tabs the caption and its chips are 1700 pt apart | organ | Fixed: chips follow the caption, same order |
| 5 | Effects: EQ knobs 22 pt, Delay knobs 24 pt, Comp and Reverb 26 pt, so labels of one row differ by up to 4 pt | [effects](../img/gui/polish-effects.png) | Fixed: one 24 pt size |
| 6 | Effects: the Comp amount knob is left aligned while the others are centred | effects | Fixed |
| 7 | Effects: the two cards of a row end at different heights; the AMP / EQ header is 2 pt lower than DELAY | effects | Fixed |
| 8 | 2x2: Organ and Piano cards end at different heights (16 pt at 1512) | [bay rows](../img/gui/polish-bay-rows.png) | Fixed: both take the taller content |
| 9 | Top bar: the Master knob sits 2 pt above the buttons | [bars right](../img/gui/polish-bars-right.png) | Fixed |
| 10 | Ribbon: MORPH 2 pt above the pills, the right group 1 pt below | [bars](../img/gui/polish-bars.png) | Fixed: one 24 pt row |
| 11 | Chips 21 pt beside a 22 pt preset field and power button | bars | Fixed: chips 22 pt |
| 12 | Footer: the keybed ends about 11 pt above the expression module | [footer](../img/gui/polish-footer.png) | Fixed: the keys fill down to it |
| 13 | Light theme: "Piano Library Not Loaded" is white on white, Quick Setup stays dark, unlit LEDs are black | [light piano](../img/gui/polish-light-piano.png) | Fixed |
| 14 | Preset browser toolbar: search, scope tabs and buttons have three heights | [browser](../img/gui/polish-browser.png) | Fixed: 26 pt |
| 15 | Settings: a window coloured band above and below the header line; an em dash in the title | [settings](../img/gui/polish-settings.png) | Fixed |
| 16 | Inline layout and Auto under 2140 pt: the Effects bay is off screen and needs horizontal scroll | | Left: by design (`min_width` 2120); fit to 14 inch screens is issue #1779 |
| 17 | At 1280x800 and 1512x945 the Synth and Effects bays are under the footer and need vertical scroll | | Left: issue #1779 owns the fit; #1793 shrinks the plugin window |
| 18 | Piano empty state and the 2x2 rows leave large empty areas in tall windows | bay rows | Left: filling them is a layout redesign |
| 19 | Drawbars do not spread over the panel in wide windows | | Left: the gap is capped on purpose (`clamp(3, 26)`) |
| 20 | Many controls are under 24 by 24 pt (chips 22 pt high, zones 15x16) | | Left and listed in `tests/snapshots/small_targets.txt`; 24 pt chips would push more of the bays under the footer |
| 21 | Effects header: the Pno/Org/Syn/Glb segments have no accessibility name | | Left: #1813 edits that block |

The open PRs named in the task: #1776, #1777 and #1778 are merged, so their fixes (program name under the tag, overlaps at the minimum window, footer zone text) were already in the screenshots. #1788, #1791, #1793 and #1798 fix no defect of this list.

## 3. Moves and their reasons

| Move | Reason |
|---|---|
| Rotary Drive to a column beside Model and Rotary | It drives the rotary speaker section; it must stay next to that group without hanging below it |
| Vib/Chorus and Percussion chips from the right edge to the caption column | Label and controls stay together at every width; rows of one panel read in one direction |
| Comp amount knob from the left edge to the card centre | Same place as the knobs of the other effect cards |

No control changes section and the order inside every row is unchanged.

## 4. Controls that appear twice

| Control | Places | Verdict |
|---|---|---|
| Open the setup wizard | Top bar Setup, banner, Piano empty state, browser empty state, Settings "Guided Setup..." | Kept: the top bar one is permanent, the banner and empty states leave once the files load, the Settings one is the way back from Settings |
| Load a sound bank | Piano empty state, Settings library tab | Kept: the empty state is a shortcut into the same tab |
| Effects focus | `FX` chip of each bay, Pno/Org/Syn/Glb in the Effects header | Kept: the chip is the shortcut from the section, as the section's effect button on the instrument |
| New program | Top bar "+ New", browser "+ New" | Kept: the browser one saves a new user preset |
| Drive | Organ rotary drive, Synth oscillator drive, Amp drive | Not duplicates: three parameters |

No duplicate is clearly unjustified, so none was removed.

## 5. Do the open control PRs move existing controls?

Control rectangles of `feat/control-coverage` (the base of both, 172 controls) against each branch, at 1280, 1512 and 1920 wide, 1600 high. Offsets in points at 1512.

| Branch | Moved or resized | What |
|---|---|---|
| `feat/controls-effects` (#1813) | 19 | Fdbk +65 x, +27 y and Delay Mix +33 x, +27 y (a second Delay header row and a Tempo knob); Low -12, Mid -25, High -38, Drv +14 x, all +4 y and 2 smaller; Comp and Reverb rows +25 y (13 controls). 16 controls added, none removed |
| `feat/controls-organ` (#1820) | 3 | Slow, Fast, Close move 13.5 down (Fast -6 x, Close +150 x); "Stop" is replaced by "Stop Mode"; 4 added. The ROTARY caption no longer shares a centre line with its chips |

## Implications

- Sizes of bars, chips, small knobs and the caption column are tokens (`theme/tokens.rs`); `tests/ux_geometry.rs` fails when they drift.
- A move shows as a diff of `tests/snapshots/modern_1512.txt`.

## Follow-ups

- Issue #1779: make the four bays fit 14 inch screens without scrolling.
- Give the Effects focus segments accessibility names after #1813.
- Read the layout chapters of the organ and piano plugin manuals before any larger regrouping.

## 6. Second pass: the pixel grid (2026-12-27)

Source: every control rectangle and painted shape of the screen at 1512x1600 (egui_kittest), with the theme the app applies at start, and screenshots at scale 1 and 2. Comparisons: [overview](../img/gui/pp-overview.png), [layer strips](../img/gui/pp-layer-strips.png), [selects](../img/gui/pp-selects.png), [card grid](../img/gui/pp-card-grid.png), [footer](../img/gui/pp-footer.png), [top bar](../img/gui/pp-top-bar.png).

The first pass measured the screen without that theme (default egui spacing and type), so its tests passed on a layout the app never showed. The harness now applies it, and rows 22 to 34 are measured that way.

| # | Defect | Measured before | Now | Test (`tests/ux_geometry.rs`) |
|---|---|---|---|---|
| 22 | Effects cards were wider than their column | right edge 1506, Piano 1502 | both 1501 | `cards_share_one_margin_and_one_gutter` |
| 23 | Synth card overflowed to the left; cards sat on fractions and half points | left 8.88, Organ 10; top 119.5 | 11 and whole points | same |
| 24 | Gutter between bay rows differed from the gutter between columns | 15 pt and 10 pt | 10 pt both | same |
| 25 | Layer letters grew past their 20x18 token and sat off the fader column | 22.3x19 | 20x18, centred | `layer_columns_are_centred_and_the_bays_share_a_content_edge` |
| 26 | Layer power off the centre of its letter and fader | 1 pt | centred | same |
| 27 | Content beside the Organ and Synth layer strips started at different x | yes | equal (`STRIP_COLUMN`) | same |
| 28 | Octave `-` and `+` of different sizes | 18.8x19 and 21.5x19, 1 pt apart | both 18x18, one line | same |
| 29 | Right half of the top bar 1 pt below the left half (framed groups taller than a button) | centres 19 and 20 | one centre line | `the_bars_and_headers_share_one_centre_line_and_height` |
| 30 | Scene `I`/`II` segments grew past 20x18 | 20.4x19 | 20x18 | same |
| 31 | Select pills 24 pt high beside 22 pt chips | 2 pt | painted 22 pt (`SELECT_FACE`), hit area stays 24 pt | `selects_and_chips_of_a_row_look_one_height` |
| 32 | Rotary stop select off the centre line of its chips | 1 pt | same centre line | same |
| 33 | Banner dismiss button did not end where the top bar ends | 2 pt short | equal | `the_right_ends_of_the_bars_line_up` |
| 34 | `HIDE KEYS` below the footer status line | 2 pt | same centre line | `the_footer_status_bar_is_on_one_line` |
| 35 | A 1 pt pure white highlight on the dark theme fader cap read as a stray line (reported by the owner, [zoom](../img/gui/pp-fader-cap.png)) | on every layer fader | replaced by one soft dark grip line in the middle of the cap (both themes, on whole pixels; white would not show on the light cap); drawbar caps had none | `the_cap_has_one_soft_grip_line_in_its_middle` (`components/fader.rs`) |

Not changed: controls under 24 pt (defect 20), and chip widths that follow their text and so fall on fractions of a point.

## 7. Third pass: rules over every screen (2026-12-27)

Source: `tests/ux_consistency.rs` over every screen of `modern_ui/screens.rs` (main, banner, inline, the four section tabs, the three Synth tabs, toast, drop hint, setup, the four browser scopes, save, the ten Settings tabs), each in the dark and light themes at 1280 and 1920 wide and at 1512 wide with the UI scale at 140 % (1080 points). Dialogs that scroll are read page by page. The standalone app's audio devices and MIDI ports are stood in for, so their cards are read too.

The owner reported two things (translated from Portuguese): "the Reset button is stuck to the +6 dB; how do we make sure this does not happen" and "some buttons, tabs and so on also have different sizes, mainly vertically". The list below is what the rules found before any layout change; the rows are now fixed and there is no exception (`tests/snapshots/ux_exceptions.txt`).

| # | Rule | Where | Found | Fix (shared part) |
|---|---|---|---|---|
| 36 | gap | Settings, every tab: the content pane kept the zero item spacing of the two panes around it | `Reset` 0 pt from `audio: waiting`; `Reset` 0 pt from the UI scale slider (which had no accessibility name, so no test saw it). The Output Trim card of `main`, which this branch does not have yet, sits in the same pane; PR 1953 owns that card | The pane restores the theme's spacing ([meter](../img/gui/uic-meter-reset.png), [scale row](../img/gui/uic-scale-row.png)) |
| 37 | height (button 24) | Settings, setup, save, browser, banner, Piano empty state, MIDI learn | 22 pt: `Reset`, `Dark` / `Light`, `Learn`, `Open Quick Setup`. 26 pt: `Select File...`, `Select .ns4b...`, `+ Add / Merge .ns4b...`, `Run`, `Cancel`, `Save as New Preset`, `Load`, `Paste`, `+ New`, `Favorites`, `Import`, `Load & Close`, `Duplicate as User Preset`. 28 pt: `Load .ns4b Bank...`, `Quick Setup`, `Start Playing`. 18 pt: `Skip for now` | `tokens::BUTTON_HEIGHT` everywhere; Settings cards set it for plain `egui` buttons ([setup](../img/gui/uic-setup.png), [save](../img/gui/uic-save.png), [browser](../img/gui/uic-browser-toolbar.png)) |
| 38 | height (segment 18) | Browser scope tabs, footer `Wheels` / `XY Pad` | 20 pt, 19 pt | `components::segment` for every segmented switch ([footer](../img/gui/uic-footer.png)) |
| 39 | height (field 24) | Number fields of Settings; text fields of browser, save, setup, Library | 22 pt; 24.4 to 27 pt | Settings cards set the height; `components::text_field` |
| 40 | text | Effects, Mod 1 header at the large text size | `Var 1` painted over `MOD 1` (12 pt) | The type select gives up width first ([zoom](../img/gui/uic-mod1-zoom.png)) |
| 41 | text | Setup, sound bank path | hint cut by the field | Field 240 pt wide |
| 42 | one close control | Setup on first run, before firmware is loaded (reported by the owner for dialogs in general) | no X; only `Skip for now` at the bottom left dismissed it. Browser, save and Settings already had the X and no bottom `Close` | The X is always drawn; `every_dialog_closes_with_one_x_at_its_top_right` holds it for every dialog of `screens.rs` ([zoom](../img/gui/uic-setup-close.png)) |
| 43 | overlap | Organ rotary row at 720 and 900 wide (found by review; no rule went below 1280) | Drive covered the stop angle select, and `Stop Mode` at 720 | Both rotary lines wrap; `no_control_covers_another_in_a_narrow_window` checks 720, 900 and 1080 ([900 wide](../img/gui/uic-rotary-900.png)). A 900 x 900 window still ran the Organ card under the Piano card (found 2026-12-29); below 1044 wide the sections are now tabs, held by `cards_keep_their_gutter_in_a_narrow_window` |
| 44 | height | Memory Protect dialog, new from `main` and now a screen | `Open Settings > System` 22 pt | 24 pt |

Heights per class (`theme/tokens.rs`): button 24, text and number field 24, chip and drop-down 22, segment 18, strip mini toggle 16, Settings sidebar row 28, ON/OFF pill 20. The browser toolbar went from 26 to 24 to match the button class.

What the rules do not see: controls without an accessibility name (the Effects source segments of defect 21 among them), the open list of a drop-down, context menus, the app update notice window and cards that need a loaded sound bank or firmware.
